//! The `satchel` command.
use satchel_build::{create, install, key_path, Event, Finding, Kind, Project};
use satchel_format::{fingerprint, load_or_create_key, Opened, Problem, Result};
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

const HELP: &str = "satchel new NAME             make a project (--plain: without a window,
                             --plugin: a plugin for Atelier)
satchel run                  build the app and open it in its sandbox
satchel build                make the .satch file to share
satchel install              build it and put it into your Satchels folder
satchel check [FILE.satch]   look for problems, or show what is in a Satchel
satchel setup                gets Rust, which apps are written in (once)
satchel key                  show your developer key's fingerprint and where it is

Add --json to run, build or check for output other programs can read.";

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

fn new(name: &str, kind: Kind) -> Result<()> {
    create(Path::new("."), name, kind)?;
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
    let p = &m.permissions;
    for (what, r) in [("notifications", &p.notifications), ("microphone", &p.microphone), ("camera", &p.camera), ("shortcuts", &p.shortcuts)] {
        if let Some(r) = r {
            println!("May ask for: {what} ({})", r.reason);
        }
    }
    Ok(())
}

fn go(args: &[&str], json: bool) -> Result<i32> {
    match args {
        ["new", name] => new(name, Kind::Window)?,
        ["new", name, "--plain"] | ["new", "--plain", name] => new(name, Kind::Plain)?,
        ["new", name, "--plugin"] | ["new", "--plugin", name] => new(name, Kind::Plugin)?,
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
            install(&pack(&p)?)?;
            println!("It is in your Satchels folder now.");
        }
        ["setup"] => {
            println!("Getting Rust and its helpers. This takes a few minutes…");
            satchel_build::set_up()?;
            println!("Ready. Make an app with: satchel new MyApp");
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
