//! Writing, checking and unpacking.
use crate::{Manifest, Problem, Result};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"SATCHEL\x01";
const CONTEXT: &[u8] = b"satchel-1\0";
const MAX_HEADER: usize = 8 << 20;
const MAX_FILES: usize = 20_000;
const MAX_SIZE: u64 = 4 << 30;
const MAX_ICON: u64 = 1 << 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub manifest: Manifest,
    pub files: Vec<Entry>,
}

/// A file to pack: its path in the app and where it is now.
pub struct Input {
    pub path: String,
    pub source: PathBuf,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn io(what: &str, e: std::io::Error) -> Problem {
    Problem::new(format!("{what}: {e}"), "Check that the file exists, that you may use it, and that the disk is not full.")
}

fn damaged(why: &str) -> Problem {
    Problem::new(format!("This Satchel is damaged or was changed ({why})."), "Download it again from its developer.")
}

/// The developer's key as people can compare it: four groups of four.
pub fn fingerprint(key: &[u8; 32]) -> String {
    let h = hex(&Sha256::digest(key)[..8]).to_uppercase();
    h.as_bytes().chunks(4).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("-")
}

/// The developer's own key, made the first time. Updates of an app have to be
/// signed with the same key, so losing it means people must reinstall.
pub fn load_or_create_key(path: &Path) -> Result<SigningKey> {
    match fs::read(path) {
        Ok(b) => {
            let seed: [u8; 32] = b.try_into().map_err(|_| Problem::new(format!("{} is not a developer key.", path.display()), "Restore the key from your backup."))?;
            Ok(SigningKey::from_bytes(&seed))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut seed = [0u8; 32];
            File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut seed)).map_err(|e| io("Making a developer key", e))?;
            if let Some(d) = path.parent() {
                fs::create_dir_all(d).map_err(|e| io("Making a developer key", e))?;
            }
            let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|e| io("Saving the developer key", e))?;
            f.write_all(&seed).and_then(|_| f.sync_all()).map_err(|e| io("Saving the developer key", e))?;
            Ok(SigningKey::from_bytes(&seed))
        }
        Err(e) => Err(io("Reading the developer key", e)),
    }
}

/// Only these places exist in an app.
fn check_path(p: &str) -> Result<()> {
    let bad = || Problem::new(format!("The file name {p:?} cannot be in a Satchel."), "Use letters, digits, spaces and . _ - + @ in names, in bin/, lib/ or resources/.");
    let parts: Vec<&str> = p.split('/').collect();
    let part = |s: &&str| {
        !s.is_empty() && *s != "." && *s != ".." && s.len() <= 200 && s.chars().all(|c| c.is_alphanumeric() || " ._-+@".contains(c))
    };
    if p.len() > 1000 || !parts.iter().all(part) {
        return Err(bad());
    }
    match parts.as_slice() {
        ["icon.svg" | "icon.png" | "LICENSE"] => Ok(()),
        ["bin", "x86_64" | "aarch64", "app"] => Ok(()),
        ["lib", "x86_64" | "aarch64", _, ..] | ["resources", _, ..] => Ok(()),
        _ => Err(bad()),
    }
}

fn check_header(h: &Header) -> Result<()> {
    h.manifest.check()?;
    if h.files.len() > MAX_FILES {
        return Err(Problem::new("The app has too many files.", format!("Keep it under {MAX_FILES}.")));
    }
    let (mut seen, mut folders, mut total) = (HashSet::new(), HashSet::new(), 0u64);
    for f in &h.files {
        check_path(&f.path)?;
        if !seen.insert(f.path.as_str()) {
            return Err(damaged("a file is in it twice"));
        }
        let mut at = f.path.as_str();
        while let Some((dir, _)) = at.rsplit_once('/') {
            folders.insert(dir);
            at = dir;
        }
        if f.run != f.path.starts_with("bin/") {
            return Err(damaged("a file may run that should not"));
        }
        if f.path.starts_with("icon.") && f.size > MAX_ICON {
            return Err(Problem::new("The icon is too big.", "Use an icon of at most 1 MB."));
        }
        total = total.checked_add(f.size).filter(|t| *t <= MAX_SIZE).ok_or_else(|| Problem::new("The app is bigger than 4 GB.", "Leave big files out and download them later."))?;
    }
    if seen.intersection(&folders).next().is_some() {
        return Err(damaged("a file has the name of a folder"));
    }
    if !seen.iter().any(|p| p.starts_with("bin/")) {
        return Err(Problem::new("There is no program in the app.", "Build it first: satchel build."));
    }
    Ok(())
}

fn hash_file(path: &Path) -> std::io::Result<(u64, String)> {
    let mut h = Sha256::new();
    let n = std::io::copy(&mut File::open(path)?, &mut h)?;
    Ok((n, hex(&h.finalize())))
}

/// Writes a signed `.satch`. The file appears only once it is complete.
pub fn pack(manifest: &Manifest, mut inputs: Vec<Input>, key: &SigningKey, out: &Path) -> Result<()> {
    inputs.sort_by(|a, b| a.path.cmp(&b.path));
    let mut files = Vec::new();
    for i in &inputs {
        let (size, sha256) = hash_file(&i.source).map_err(|e| io(&i.source.display().to_string(), e))?;
        files.push(Entry { run: i.path.starts_with("bin/"), path: i.path.clone(), size, sha256 });
    }
    let header = Header { manifest: manifest.clone(), files };
    check_header(&header)?;
    manifest.check_signer(key.verifying_key().as_bytes())?;
    let json = serde_json::to_vec(&header).expect("header");
    let signature = key.sign(&[CONTEXT, &json].concat());

    let part = out.with_extension("satch-part");
    let write = || -> std::io::Result<()> {
        let mut f = File::create(&part)?;
        f.write_all(MAGIC)?;
        f.write_all(key.verifying_key().as_bytes())?;
        f.write_all(&signature.to_bytes())?;
        f.write_all(&(json.len() as u32).to_le_bytes())?;
        f.write_all(&json)?;
        let mut z = zstd::Encoder::new(f, 15)?;
        for i in &inputs {
            std::io::copy(&mut File::open(&i.source)?, &mut z)?;
        }
        z.finish()?.sync_all()?;
        fs::rename(&part, out)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&part);
        io(&out.display().to_string(), e)
    })
}

/// A `.satch` whose header and signature are checked. The contents are checked
/// while they are unpacked.
pub struct Opened {
    pub header: Header,
    pub key: [u8; 32],
    rest: BufReader<File>,
}

impl Opened {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|e| io(&path.display().to_string(), e))?;
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err(damaged("not a file"));
        }
        let mut r = BufReader::new(file);
        let mut start = [0u8; 8 + 32 + 64 + 4];
        r.read_exact(&mut start).map_err(|_| damaged("too short"))?;
        if &start[..8] != MAGIC {
            return Err(Problem::new("This is not a Satchel, or it was made for a newer MAN.", "Update MAN, or download the app again."));
        }
        let key: [u8; 32] = start[8..40].try_into().unwrap();
        let signature = Signature::from_bytes(start[40..104].try_into().unwrap());
        let len = u32::from_le_bytes(start[104..].try_into().unwrap()) as usize;
        if len > MAX_HEADER {
            return Err(damaged("header too long"));
        }
        let mut json = vec![0; len];
        r.read_exact(&mut json).map_err(|_| damaged("too short"))?;
        VerifyingKey::from_bytes(&key)
            .and_then(|k| k.verify_strict(&[CONTEXT, &json].concat(), &signature))
            .map_err(|_| damaged("wrong signature"))?;
        let header: Header = serde_json::from_slice(&json).map_err(|_| damaged("unreadable header"))?;
        check_header(&header)?;
        header.manifest.check_signer(&key)?;
        Ok(Self { header, key, rest: r })
    }

    pub fn size(&self) -> u64 {
        self.header.files.iter().map(|f| f.size).sum()
    }

    pub fn has_program(&self, arch: &str) -> bool {
        self.header.files.iter().any(|f| f.path == format!("bin/{arch}/app"))
    }

    /// The icon's ending and contents, for showing the file before it is unpacked.
    pub fn icon(self) -> Result<Option<(&'static str, Vec<u8>)>> {
        let mut z = zstd::Decoder::with_buffer(self.rest).map_err(|_| damaged("contents"))?;
        z.window_log_max(27).map_err(|_| damaged("contents"))?;
        for f in &self.header.files {
            let kind = match f.path.as_str() {
                "icon.svg" => "svg",
                "icon.png" => "png",
                _ => {
                    std::io::copy(&mut (&mut z).take(f.size), &mut std::io::sink()).map_err(|_| damaged("contents"))?;
                    continue;
                }
            };
            let mut b = Vec::new();
            (&mut z).take(f.size).read_to_end(&mut b).map_err(|_| damaged("contents"))?;
            return if hex(&Sha256::digest(&b)) == f.sha256 { Ok(Some((kind, b))) } else { Err(damaged(&f.path)) };
        }
        Ok(None)
    }

    /// Unpacks into `dest`, which must not exist yet. Programs and libraries for
    /// other processors are checked but not written. On an error nothing stays.
    pub fn unpack(self, dest: &Path, arch: &str) -> Result<Header> {
        fs::create_dir(dest).map_err(|e| io(&dest.display().to_string(), e))?;
        let header = self.header.clone();
        self.write_files(dest, arch).inspect_err(|_| {
            let _ = fs::remove_dir_all(dest);
        })?;
        Ok(header)
    }

    fn write_files(self, dest: &Path, arch: &str) -> Result<()> {
        let mut z = zstd::Decoder::with_buffer(self.rest).map_err(|_| damaged("contents"))?;
        z.window_log_max(27).map_err(|_| damaged("contents"))?;
        let mut buf = vec![0u8; 1 << 17];
        for f in &self.header.files {
            let foreign = ["bin/", "lib/"].iter().any(|d| f.path.starts_with(d)) && f.path.split('/').nth(1) != Some(arch);
            let mut out = if foreign {
                None
            } else {
                let to = dest.join(&f.path);
                fs::create_dir_all(to.parent().unwrap()).map_err(|e| io(&f.path, e))?;
                Some(OpenOptions::new().write(true).create_new(true).mode(0o600).open(&to).map_err(|e| io(&f.path, e))?)
            };
            let (mut left, mut h) = (f.size, Sha256::new());
            while left > 0 {
                let want = left.min(buf.len() as u64) as usize;
                let n = z.read(&mut buf[..want]).map_err(|_| damaged("contents"))?;
                if n == 0 {
                    return Err(damaged("too short"));
                }
                h.update(&buf[..n]);
                if let Some(o) = &mut out {
                    o.write_all(&buf[..n]).map_err(|e| io(&f.path, e))?;
                }
                left -= n as u64;
            }
            if hex(&h.finalize()) != f.sha256 {
                return Err(damaged(&f.path));
            }
            if let Some(o) = out {
                let mode = if f.run { 0o555 } else { 0o444 };
                o.set_permissions(fs::Permissions::from_mode(mode)).map_err(|e| io(&f.path, e))?;
            }
        }
        if z.read(&mut buf[..1]).map_err(|_| damaged("contents"))? != 0 {
            return Err(damaged("more data than listed"));
        }
        Ok(())
    }
}
