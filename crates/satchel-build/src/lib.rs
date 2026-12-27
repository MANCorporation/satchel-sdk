//! From a project folder to a `.satch`, with problems people can act on.
use satchel_format::{load_or_create_key, pack, Input, Manifest, Problem, Result};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ARCH: &str = std::env::consts::ARCH;

/// One thing the compiler found.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Finding {
    pub error: bool,
    pub message: String,
    pub file: Option<PathBuf>,
    pub line: usize,
    pub column: usize,
    /// The line of code it is about.
    pub code: String,
    /// What it means, in plain words, when we know it.
    pub meaning: Option<String>,
    pub fix: Option<String>,
    /// A change the compiler is sure about, ready to apply.
    pub change: Option<Change>,
}

/// Replace these bytes of the file with this text.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Change {
    pub file: PathBuf,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

fn meaning(code: &str) -> Option<&'static str> {
    Some(match code {
        "E0382" => "This value was given away earlier, so it cannot be used again here.",
        "E0499" | "E0502" => "The value is being changed while something else is still using it.",
        "E0505" => "The value is given away while something else is still using it.",
        "E0308" => "One kind of value is needed here, but another kind is given.",
        "E0425" => "This name does not exist here. It may be misspelled, or missing a `use` line.",
        "E0433" | "E0432" => "This module or crate was not found. It may be misspelled or missing in Cargo.toml.",
        "E0599" => "This kind of value does not have a function with that name.",
        "E0384" | "E0596" => "Values cannot be changed unless they are made with `let mut`.",
        "E0597" => "The value disappears while something still points to it.",
        "E0277" => "This kind of value cannot do what is needed here.",
        "E0061" => "The function was called with the wrong number of values.",
        "E0373" => "This code runs later, so it has to own what it uses: write `move` before the ||.",
        "E0004" => "Not every possible case is handled.",
        _ => return None,
    })
}

fn finding(m: &Value, root: &Path) -> Option<Finding> {
    let level = m["level"].as_str()?;
    if !(level.starts_with("error") || level == "warning") {
        return None;
    }
    let spans = m["spans"].as_array()?;
    let at = spans.iter().find(|s| s["is_primary"] == true);
    // "aborting due to 2 previous errors" and the like say nothing new.
    if at.is_none() && m["code"].is_null() && (m["message"].as_str()?.contains("previous error") || m["message"].as_str()?.contains("emitted")) {
        return None;
    }
    let path = |s: &Value| Some(root.join(s["file_name"].as_str()?));
    let children = m["children"].as_array().map(Vec::as_slice).unwrap_or_default();
    let help: Vec<&str> = children.iter().filter(|c| c["level"] == "help").filter_map(|c| c["message"].as_str()).filter(|t| !t.starts_with("for further information")).collect();
    let change = children.iter().find_map(|c| {
        let s = c["spans"].as_array()?;
        let [s] = s.as_slice() else { return None };
        (s["suggestion_applicability"] == "MachineApplicable").then_some(())?;
        Some(Change { file: path(s)?, start: s["byte_start"].as_u64()? as usize, end: s["byte_end"].as_u64()? as usize, text: s["suggested_replacement"].as_str()?.into() })
    });
    let label = at.and_then(|s| s["label"].as_str());
    let fix = match (help.is_empty(), &change) {
        (true, _) => label.map(str::to_owned),
        (false, Some(c)) if !c.text.trim().is_empty() => Some(format!("{}: `{}`", help[0].trim_end_matches(':'), c.text.trim())),
        _ => Some(help.join("; ")),
    };
    let message = m["message"].as_str()?;
    if message.starts_with("linking with") {
        return Some(unlinked(children));
    }
    Some(Finding {
        error: level.starts_with("error"),
        message: message.into(),
        file: at.and_then(path),
        line: at.and_then(|s| s["line_start"].as_u64()).unwrap_or(0) as usize,
        column: at.and_then(|s| s["column_start"].as_u64()).unwrap_or(0) as usize,
        code: at.and_then(|s| s["text"][0]["text"].as_str()).unwrap_or_default().trim().into(),
        meaning: m["code"]["code"].as_str().and_then(meaning).map(Into::into),
        fix,
        change,
    })
}

/// The linker's own words are in the notes, between long command lines.
fn unlinked(notes: &[Value]) -> Finding {
    let said: Vec<&str> = notes.iter().filter_map(|n| n["message"].as_str()).flat_map(str::lines).map(str::trim).collect();
    let why = said.iter().find(|l| l.contains("error: ") || l.contains("undefined") || l.contains("cannot find")).or(said.last()).copied().unwrap_or_default();
    let library = ["unable to find library -l", "cannot find -l"].iter().find_map(|w| why.split_once(w)).and_then(|(_, l)| l.split([':', ' ']).next());
    Finding {
        error: true,
        message: match library { Some(l) => format!("The library {l} is missing."), None => "The parts of the program do not fit together.".into() },
        file: None,
        line: 0,
        column: 0,
        code: why.into(),
        meaning: Some("The code is fine by itself, but the last step, putting it together with the libraries it uses, failed.".into()),
        fix: Some(match library {
            Some(l) => format!("Put lib{l}.so into the project's lib/{} folder, or remove the crate that needs it from Cargo.toml.", std::env::consts::ARCH),
            None => "See the line above. If you just added a crate that needs a system library, look for a version of it written in Rust only.".into(),
        }),
        change: None,
    }
}

/// What kind of project to make.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// An app with a window drawn in Atelier.
    Window,
    /// An app without a window.
    Plain,
    /// A plugin for Atelier.
    Plugin,
}

const ICON: &[u8] = include_bytes!("../../../templates/icon.png");

/// The middle of a new app's id, from the user's name; never one that belongs to the system.
fn owner(user: &str) -> String {
    let id = user.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    let prefix = format!("com.{id}.");
    let taken = prefix == satchel_format::OWN || satchel_format::RESERVED.contains(&prefix.as_str());
    if id.starts_with(|c: char| c.is_ascii_lowercase()) && !taken { id } else { "example".into() }
}

/// Makes the project `name` in the folder `place`.
pub fn create(place: &Path, name: &str, kind: Kind) -> Result<PathBuf> {
    let short: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    if !short.starts_with(|c: char| c.is_ascii_lowercase()) || name.contains(['/', '"', '\\']) || name.chars().count() > 40 {
        return Err(Problem::new(format!("{name:?} cannot be a project's name."), "Start with a letter from a to z, and use at most 40 characters."));
    }
    let dir = place.join(name);
    let failed = |e: std::io::Error| Problem::new(format!("{}: {e}", dir.display()), "Choose another name or folder.");
    fs::create_dir(&dir).map_err(failed)?;
    fs::create_dir_all(dir.join("src")).map_err(failed)?;
    fs::create_dir_all(dir.join("resources")).map_err(failed)?;
    let (main, features) = match kind {
        Kind::Window => (include_str!("../../../templates/window/src/main.rs"), "[\"ui\"]"),
        Kind::Plain => (include_str!("../../../templates/plain/src/main.rs"), "[]"),
        Kind::Plugin => (include_str!("../../../templates/plugin/src/main.rs"), "[]"),
    };
    // A copy of the SDK on this computer wins over the one online.
    let places = [std::env::var("SATCHEL_SDK").map(PathBuf::from).unwrap_or_default(), "/usr/share/satchel-sdk".into(), Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")];
    let sdk = match places.iter().filter(|p| p.is_absolute()).find_map(|p| p.join("crates/satchel").canonicalize().ok()) {
        // Beside the project: a path that is right from inside a sandbox and from outside.
        Some(p) if place.canonicalize().is_ok_and(|b| p.starts_with(b)) => format!("path = {:?}", Path::new("..").join(p.strip_prefix(place.canonicalize().unwrap()).unwrap()).display().to_string()),
        Some(p) => format!("path = {:?}", p.display().to_string()),
        None => "git = \"https://github.com/MANCorporation/satchel-sdk\"".into(),
    };
    let user = std::env::var("USER").unwrap_or_default();
    let id = owner(&user);
    let developer = if user.is_empty() { "Your name" } else { &user };
    let plugin = if kind == Kind::Plugin { "plugin = \"atelier\"\n" } else { "" };
    let mut files = vec![
        ("Cargo.toml", format!("[package]\nname = \"{short}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nsatchel = {{ {sdk}, features = {features} }}\n\n[profile.release]\nlto = \"thin\"\nstrip = true\n\n[workspace]\n")),
        ("satchel.toml", format!("# Who your app is. The id is its own for ever: an update keeps it.\nid = \"com.{id}.{short}\"\nname = \"{name}\"\nversion = \"1.0\"\ndeveloper = \"{developer}\"\nsummary = \"\"\n{plugin}\n# What the app may ask the user for. Remove the # and say why:\n#[permissions.internet]\n#reason = \"To load the weather\"\n#hosts = [\"api.example.com\"]\n#\n#[permissions.notifications]\n#reason = \"To tell you when it is done\"\n")),
        ("src/main.rs", main.replace("@NAME@", name)),
        (".gitignore", "/target\n/build\n".into()),
    ];
    if kind == Kind::Window {
        files.push(("src/window.ui", include_str!("../../../templates/window/src/window.ui").replace("@NAME@", &name.replace('&', "&amp;").replace('<', "&lt;"))));
    }
    for (f, text) in files {
        fs::write(dir.join(f), text).map_err(failed)?;
    }
    fs::write(dir.join("icon.png"), ICON).map_err(failed)?;
    Ok(dir)
}

/// Copies a finished `.satch` into the user's Satchels folder, where it appears at once.
pub fn install(file: &Path) -> Result<PathBuf> {
    let folder = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join("Satchels");
    let name = file.file_name().unwrap_or_default();
    let (to, part) = (folder.join(name), folder.join(format!(".{}", name.to_string_lossy())));
    fs::create_dir_all(&folder).and_then(|_| fs::copy(file, &part)).and_then(|_| fs::rename(&part, &to)).map_err(|e| Problem::new(format!("{}: {e}", to.display()), "Check the Satchels folder."))?;
    Ok(to)
}

/// cargo, able to build on a MAN as it comes: the SDK's package brings a compiler and what the
/// linker needs of MAN's own window libraries.
pub fn cargo() -> Command {
    tool("cargo")
}

/// One of Rust's programs, also when only `satchel setup` has fetched it.
pub fn tool(name: &str) -> Command {
    let mut c = Command::new(name);
    let unset = |k: &str| std::env::var_os(k).is_none();
    let path = std::env::var_os("PATH").unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME") {
        let all = std::env::split_paths(&path).chain([Path::new(&home).join(".cargo/bin")]);
        if let Ok(all) = std::env::join_paths(all) {
            c.env("PATH", all);
        }
    }
    let sdk = std::env::var_os("SATCHEL_SDK_TOOLS").map(PathBuf::from).unwrap_or_else(|| "/usr/lib/satchel-sdk".into());
    if sdk.join("pkgconfig").is_dir() && unset("PKG_CONFIG_PATH") {
        c.env("PKG_CONFIG_PATH", sdk.join("pkgconfig"));
        c.env("LIBRARY_PATH", sdk.join("link"));
    }
    if sdk.join("bin/cc").is_file() && unset("CC") {
        c.env("CC", sdk.join("bin/cc")).env("AR", sdk.join("bin/ar")).env("PKG_CONFIG", sdk.join("bin/pkgconf"));
        c.env(format!("CARGO_TARGET_{}_UNKNOWN_LINUX_GNU_LINKER", std::env::consts::ARCH.to_uppercase()), sdk.join("bin/cc"));
    }
    c
}

/// Does this program of Rust's work here?
pub fn has(name: &str) -> bool {
    tool(name).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Gets Rust and its helpers, from Rust's own makers, into the user's home. What is there stays.
pub fn set_up() -> Result<()> {
    let net = "Check the internet connection, then try again.";
    let run = |c: &mut Command| match c.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(Problem::new(format!("Rust could not be set up: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("no reason given")), net)),
        Err(e) => Err(Problem::new(format!("Rust could not be set up: {e}"), net)),
    };
    if !has("rustup") {
        if has("cargo") {
            return Err(Problem::new("This Rust did not come from rustup.", "Install rust-analyzer the way Rust was installed."));
        }
        let d = tempfile::tempdir().map_err(|e| Problem::new(e.to_string(), "Is the disk full?"))?;
        let from = format!("https://static.rust-lang.org/rustup/dist/{}-unknown-linux-gnu/rustup-init", std::env::consts::ARCH);
        for end in ["", ".sha256"] {
            run(Command::new("curl").args(["-fsSL", "--proto", "=https", "--retry", "3", "-o"]).arg(d.path().join(format!("rustup-init{end}"))).arg(format!("{from}{end}")))?;
        }
        let want = fs::read_to_string(d.path().join("rustup-init.sha256")).unwrap_or_default();
        let got = Command::new("sha256sum").arg(d.path().join("rustup-init")).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        if want.split_whitespace().next().is_none_or(|w| w.len() != 64 || !got.starts_with(w)) {
            return Err(Problem::new("The download of Rust was damaged.", net));
        }
        run(Command::new("chmod").arg("755").arg(d.path().join("rustup-init")))?;
        run(Command::new(d.path().join("rustup-init")).args(["-y", "--no-modify-path", "--profile", "minimal", "--default-toolchain", "stable"]))?;
    } else if !has("cargo") {
        run(tool("rustup").args(["default", "stable"]))?;
    }
    run(tool("rustup").args(["component", "add", "rust-analyzer", "rust-src", "rustfmt"]))
}

pub struct Project {
    pub root: PathBuf,
    pub manifest: Manifest,
}

pub enum Event<'a> {
    /// Another part is finished: its name.
    Step(&'a str),
    Finding(Finding),
}

impl Project {
    /// The project in this folder or one above it.
    pub fn find(from: &Path) -> Result<Self> {
        let from = from.canonicalize().map_err(|e| Problem::new(format!("{}: {e}", from.display()), "Check the folder's name."))?;
        let root = from.ancestors().find(|d| d.join("satchel.toml").is_file()).ok_or_else(|| Problem::new("There is no satchel.toml here.", "Go into the project's folder, or make a project: satchel new MyApp."))?;
        let text = fs::read_to_string(root.join("satchel.toml")).map_err(|e| Problem::new(format!("satchel.toml: {e}"), "Check the file."))?;
        Ok(Self { root: root.into(), manifest: Manifest::from_toml(&text)? })
    }

    /// Where `satchel run` finds the app, laid out as on a user's computer.
    pub fn stage(&self) -> PathBuf {
        self.root.join("target/satchel/app")
    }

    pub fn output(&self) -> PathBuf {
        self.root.join("build").join(format!("{}.satch", self.manifest.name.replace('/', "-")))
    }

    /// Compiles the program and lays the app out. `Ok(None)`: there were errors, already reported.
    pub fn build(&self, release: bool, mut tell: impl FnMut(Event)) -> Result<Option<PathBuf>> {
        let mut c = cargo();
        c.args(["build", "--message-format=json"]).current_dir(&self.root).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // Libraries the project brings itself.
        let own = self.root.join("lib").join(std::env::consts::ARCH);
        if own.is_dir() {
            let more = c.get_envs().find(|(k, _)| *k == "LIBRARY_PATH").and_then(|(_, v)| v.map(ToOwned::to_owned)).or_else(|| std::env::var_os("LIBRARY_PATH"));
            let mut all = own.into_os_string();
            if let Some(m) = more {
                all.push(":");
                all.push(m);
            }
            c.env("LIBRARY_PATH", all);
        }
        if release {
            c.arg("--release");
        }
        let mut child = c.spawn().map_err(|_| Problem::new("Rust is not installed.", "Set it up with: satchel setup"))?;
        let mut err = child.stderr.take().unwrap();
        let errors = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            s
        });
        let (mut programs, mut reported) = (Vec::new(), false);
        for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(std::io::Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            match v["reason"].as_str() {
                Some("compiler-message") => {
                    if let Some(f) = finding(&v["message"], &self.root) {
                        reported |= f.error;
                        tell(Event::Finding(f));
                    }
                }
                Some("compiler-artifact") => {
                    tell(Event::Step(v["target"]["name"].as_str().unwrap_or_default()));
                    if let Some(p) = v["executable"].as_str() {
                        programs.push(PathBuf::from(p));
                    }
                }
                _ => {}
            }
        }
        let ok = child.wait().is_ok_and(|s| s.success());
        let errors = errors.join().unwrap_or_default();
        if !ok {
            if reported {
                return Ok(None);
            }
            return Err(Problem::new(errors.trim().trim_start_matches("error: ").to_owned(), cargo_fix(&errors)));
        }
        let [program] = programs.as_slice() else {
            return Err(Problem::new(format!("The project makes {} programs; an app has exactly one.", programs.len()), "Keep one src/main.rs, and move other programs to their own project."));
        };
        self.lay_out(program)?;
        Ok(Some(self.stage()))
    }

    fn lay_out(&self, program: &Path) -> Result<()> {
        let failed = |p: &Path| { let p = p.display().to_string(); move |e: std::io::Error| Problem::new(format!("{p}: {e}"), "Check the file, and that the disk is not full.") };
        let stage = self.stage();
        let _ = fs::remove_dir_all(&stage);
        let bin = stage.join("bin").join(ARCH);
        fs::create_dir_all(&bin).map_err(failed(&bin))?;
        fs::copy(program, bin.join("app")).map_err(failed(program))?;
        for f in ["satchel.toml", "icon.svg", "icon.png", "LICENSE"] {
            let from = self.root.join(f);
            if from.is_file() {
                fs::copy(&from, stage.join(f)).map_err(failed(&from))?;
            }
        }
        for d in ["resources", "lib"] {
            let mut files = Vec::new();
            walk(&self.root.join(d), d, &mut files)?;
            for i in files {
                let to = stage.join(&i.path);
                fs::create_dir_all(to.parent().unwrap()).map_err(failed(&to))?;
                fs::copy(&i.source, &to).map_err(failed(&i.source))?;
            }
        }
        fs::create_dir_all(stage.join("resources")).map_err(failed(&stage))
    }

    /// Turns the laid out app into a signed `.satch`.
    pub fn pack(&self, key: &Path) -> Result<PathBuf> {
        let mut inputs = Vec::new();
        walk(&self.stage(), "", &mut inputs)?;
        inputs.retain(|i| i.path != "satchel.toml");
        let out = self.output();
        fs::create_dir_all(out.parent().unwrap()).map_err(|e| Problem::new(format!("{}: {e}", out.display()), "Check that you may write there."))?;
        pack(&self.manifest, inputs, &load_or_create_key(key)?, &out)?;
        Ok(out)
    }
}

fn cargo_fix(errors: &str) -> &'static str {
    if errors.contains(".pc") || errors.contains("pkg-config") {
        "Install the parts for making windows: sudo apt install libgtk-4-dev libadwaita-1-dev."
    } else if errors.contains("failed to parse manifest") || errors.contains("Cargo.toml") {
        "Look at Cargo.toml at the place named above."
    } else if errors.contains("download") || errors.contains("resolve host") || errors.contains("network") {
        "Check the internet connection and try again."
    } else {
        "Read the last lines above; they name the part that failed."
    }
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<Input>) -> Result<()> {
    let failed = |e: std::io::Error| Problem::new(format!("{}: {e}", dir.display()), "Check the folder.");
    if !dir.exists() {
        return Ok(());
    }
    for e in fs::read_dir(dir).map_err(failed)? {
        let e = e.map_err(failed)?;
        let name = e.file_name().into_string().map_err(|n| Problem::new(format!("{n:?} has a name that cannot be packed."), "Rename the file."))?;
        if name.starts_with('.') {
            continue;
        }
        let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let kind = e.file_type().map_err(failed)?;
        if kind.is_dir() {
            walk(&e.path(), &path, out)?;
        } else if kind.is_file() {
            out.push(Input { path, source: e.path() });
        } else {
            return Err(Problem::new(format!("{path} is a link."), "Put the file itself there."));
        }
    }
    Ok(())
}

/// Where the developer's key is kept; SATCHEL_KEY names another one.
pub fn key_path() -> PathBuf {
    if let Some(k) = std::env::var_os("SATCHEL_KEY") {
        return k.into();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let own = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("satchel/developer.key");
    // Atelier, in its sandbox, keeps it with the projects. One developer, one key.
    let atelier = home.join("Atelier/.developer.key");
    if !own.exists() && atelier.exists() { atelier } else { own }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_app_never_takes_the_systems_id() {
        assert_eq!(["Anna", "man", "MANCorporation", "", "7up"].map(owner), ["anna", "example", "example", "example", "example"]);
    }

    #[test]
    fn a_missing_library_is_named() {
        let notes = [serde_json::json!({"level": "note", "message": " \"cc\" \"-lfoo\""}), serde_json::json!({"level": "note", "message": "rust-lld: error: unable to find library -lfoo\ncollect2: error: ld returned 1 exit status"})];
        let f = unlinked(&notes);
        assert_eq!(f.message, "The library foo is missing.");
        assert!(f.fix.unwrap().contains("libfoo.so"));
    }
}
