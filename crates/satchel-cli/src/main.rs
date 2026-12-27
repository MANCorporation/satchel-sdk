//! The `satchel` command.
use satchel_build::{key_path, Event, Finding, Project};
use satchel_format::{fingerprint, load_or_create_key, Opened, Problem, Result};
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

const HELP: &str = "satchel new NAME [--plain]   make a project (--plain: without a window)
satchel run                  build the app and open it in its sandbox
satchel build                make the .satch file to share
satchel install              build it and put it into your Satchels folder
satchel check [FILE.satch]   look for problems, or show what is in a Satchel
satchel key                  show your developer key's fingerprint and where it is

Add --json to run, build or check for output other programs can read.";

const WINDOW: [&str; 2] = [include_str!("../../../templates/window/src/main.rs"), "[\"ui\"]"];
const PLAIN: [&str; 2] = [include_str!("../../../templates/plain/src/main.rs"), "[]"];
const ICON: &str = include_str!("../../../templates/icon.svg");

fn paint(code: &str, s: &str) -> String {
    if std::io::stderr().is_terminal() { format!("\x1b[{code}m{s}\x1b[0m") } else { s.into() }
}

fn show(f: &Finding, root: &Path) {
    let word = if f.error { paint("1;31", "Error") } else { paint("1;33", "Warning") };
    eprintln!("\n{word}: {}", f.message);
    if let Some(file) = &f.file {
        eprintln!("  Where: {}, line {}, column {}", file.strip_prefix(root).unwrap_or(file).display(), f.line, f.column);
    }
    if !f.code.is_empty() {
        eprintln!("         {}", paint("1", &f.code));
    }
    if let Some(m) = &f.meaning {
        eprintln!("  What it means: {m}");
    }
    if let Some(x) = &f.fix {
        eprintln!("  How to fix it: {}", paint("32", x));
    }
}

fn build(release: bool, json: bool) -> Result<Option<Project>> {
    let p = Project::find(Path::new("."))?;
    let (mut errors, mut warnings) = (0, 0);
    let done = p.build(release, |e| match e {
        Event::Step(name) if json => println!("{}", serde_json::json!({ "step": name })),
        Event::Step(name) => {
            if std::io::stderr().is_terminal() {
                eprint!("\r\x1b[KBuilding… {name}");
            }
        }
        Event::Finding(f) => {
            if f.error { errors += 1 } else { warnings += 1 }
            if json {
                println!("{}", serde_json::json!({ "finding": f }));
            } else {
                show(&f, &p.root);
            }
        }
    })?;
    if std::io::stderr().is_terminal() {
        eprint!("\r\x1b[K");
    }
    if done.is_none() {
        eprintln!("\n{errors} error{} to fix, {warnings} warning{}.", if errors == 1 { "" } else { "s" }, if warnings == 1 { "" } else { "s" });
        return Ok(None);
    }
    Ok(Some(p))
}

fn new(name: &str, plain: bool) -> Result<()> {
    let short: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    if !short.starts_with(|c: char| c.is_ascii_lowercase()) || name.contains(['/', '"', '\\']) || name.chars().count() > 40 {
        return Err(Problem::new(format!("{name:?} cannot be a project's name."), "Start with a letter from a to z, and use at most 40 characters."));
    }
    let dir = PathBuf::from(name);
    let failed = |e: std::io::Error| Problem::new(format!("{}: {e}", dir.display()), "Choose another name or folder.");
    fs::create_dir(&dir).map_err(failed)?;
    fs::create_dir_all(dir.join("src")).map_err(failed)?;
    fs::create_dir_all(dir.join("resources")).map_err(failed)?;
    let [main, features] = if plain { PLAIN } else { WINDOW };
    // A copy of the SDK on this computer wins over the one online.
    let local = std::env::var("SATCHEL_SDK").map(PathBuf::from).unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let sdk = match local.join("crates/satchel").canonicalize() {
        Ok(p) => format!("path = {:?}", p.display().to_string()),
        Err(_) => "git = \"https://github.com/MANCorporation/satchel-sdk\"".into(),
    };
    let user = std::env::var("USER").unwrap_or_default();
    let id: String = user.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    let id = if id.starts_with(|c: char| c.is_ascii_lowercase()) { id } else { "example".into() };
    let files = [
        ("Cargo.toml", format!("[package]\nname = \"{short}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nsatchel = {{ {sdk}, features = {features} }}\n\n[profile.release]\nlto = \"thin\"\nstrip = true\n\n[workspace]\n")),
        ("satchel.toml", format!("# Who your app is. The id is its own for ever: an update keeps it.\nid = \"com.{id}.{short}\"\nname = \"{name}\"\nversion = \"1.0\"\ndeveloper = \"{}\"\nsummary = \"\"\n\n# What the app may ask the user for. Remove the # and say why:\n#[permissions.internet]\n#reason = \"To load the weather\"\n#hosts = [\"api.example.com\"]\n#\n#[permissions.notifications]\n#reason = \"To tell you when it is done\"\n", if user.is_empty() { "Your name" } else { &user })),
        ("src/main.rs", main.replace("@NAME@", name)),
        ("icon.svg", ICON.into()),
        (".gitignore", "/target\n/build\n".into()),
    ];
    for (f, text) in files {
        fs::write(dir.join(f), text).map_err(failed)?;
    }
    println!("{name} is ready.\n\n  cd {name:?}\n  satchel run");
    Ok(())
}

fn runtime() -> PathBuf {
    std::env::var_os("SATCHEL_RUN").unwrap_or_else(|| "satchel-run".into()).into()
}

fn pack(p: &Project) -> Result<PathBuf> {
    let out = p.pack(&key_path())?;
    // Read back what others will read.
    let size = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    Opened::open(&out)?;
    println!("{} is ready to share ({:.1} MB).", out.display(), size as f64 / 1e6);
    Ok(out)
}

fn describe(file: &Path) -> Result<()> {
    let o = Opened::open(file)?;
    let m = &o.header.manifest;
    println!("{} {} ({})\nMade by: {}, key {}\nSize: {:.1} MB in {} files", m.name, m.version, m.id, m.developer, fingerprint(&o.key), o.size() as f64 / 1e6, o.header.files.len());
    println!("Processors: {}", ["x86_64", "aarch64"].into_iter().filter(|a| o.has_program(a)).collect::<Vec<_>>().join(", "));
    match &m.permissions.internet {
        Some(i) if i.hosts.is_empty() => println!("May ask for: internet ({})", i.reason),
        Some(i) => println!("May ask for: internet, only {} ({})", i.hosts.join(", "), i.reason),
        None => {}
    }
    if let Some(n) = &m.permissions.notifications {
        println!("May ask for: notifications ({})", n.reason);
    }
    Ok(())
}

fn go(args: &[&str], json: bool) -> Result<i32> {
    match args {
        ["new", name] => new(name, false)?,
        ["new", name, "--plain"] | ["new", "--plain", name] => new(name, true)?,
        ["run"] => {
            let Some(p) = build(false, json)? else { return Ok(1) };
            let s = Command::new(runtime()).arg("--dev").arg(p.stage()).status().map_err(|_| Problem::new("MAN's Satchel support is missing.", "`satchel run` needs a computer with MAN."))?;
            return Ok(s.code().unwrap_or(1));
        }
        ["check"] => return Ok(if build(false, json)?.is_some() { println!("No errors."); 0 } else { 1 }),
        ["check", file] => describe(Path::new(file))?,
        ["build"] => match build(true, json)? {
            Some(p) => drop(pack(&p)?),
            None => return Ok(1),
        },
        ["install"] => {
            let Some(p) = build(true, json)? else { return Ok(1) };
            let out = pack(&p)?;
            let folder = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join("Satchels");
            let (name, to) = (out.file_name().unwrap(), folder.join(out.file_name().unwrap()));
            let part = folder.join(format!(".{}", name.to_string_lossy()));
            fs::create_dir_all(&folder).and_then(|_| fs::copy(&out, &part)).and_then(|_| fs::rename(&part, &to)).map_err(|e| Problem::new(format!("{}: {e}", to.display()), "Check the Satchels folder."))?;
            println!("It is in your Satchels folder now.");
        }
        ["key"] => {
            let k = load_or_create_key(&key_path())?;
            println!("{}\n{}\nKeep a copy of this file somewhere safe and never share it: without it you cannot update your apps.", fingerprint(k.verifying_key().as_bytes()), key_path().display());
        }
        _ => println!("{HELP}"),
    }
    Ok(0)
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    args.retain(|a| a != "--json");
    let code = go(&args.iter().map(String::as_str).collect::<Vec<_>>(), json).unwrap_or_else(|p| {
        if json {
            println!("{}", serde_json::json!({ "problem": { "message": p.message, "fix": p.fix } }));
        } else {
            eprintln!("{}: {p}", paint("1;31", "Error"));
        }
        1
    });
    std::process::exit(code);
}
