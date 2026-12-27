use satchel_format::*;
use std::fs;
use std::path::PathBuf;

const TOML: &str = "id = \"com.example.hello\"\nname = \"Hello\"\nversion = \"1.0\"\ndeveloper = \"Example\"\n";

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("satchel-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn make(d: &std::path::Path) -> PathBuf {
    fs::write(d.join("app"), b"program".repeat(5000)).unwrap();
    fs::write(d.join("pic"), b"").unwrap();
    let key = load_or_create_key(&d.join("key")).unwrap();
    let out = d.join("Hello.satch");
    let input = |p: &str, s: &str| Input { path: p.into(), source: d.join(s) };
    pack(&Manifest::from_toml(TOML).unwrap(), vec![input("resources/a b/pic.png", "pic"), input("bin/x86_64/app", "app"), input("bin/aarch64/app", "app")], &key, &out).unwrap();
    out
}

#[test]
fn round_trip_unpacks_only_this_processor() {
    let d = dir("round");
    let o = Opened::open(&make(&d)).unwrap();
    assert!(o.has_program("aarch64"));
    let h = o.unpack(&d.join("out"), "x86_64").unwrap();
    assert_eq!(h.manifest.name, "Hello");
    assert_eq!(fs::read(d.join("out/bin/x86_64/app")).unwrap(), b"program".repeat(5000));
    assert!(d.join("out/resources/a b/pic.png").exists() && !d.join("out/bin/aarch64").exists());
    assert_eq!(load_or_create_key(&d.join("key")).unwrap().to_bytes(), load_or_create_key(&d.join("key")).unwrap().to_bytes());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn any_changed_or_missing_byte_is_refused() {
    let d = dir("change");
    let good = fs::read(make(&d)).unwrap();
    let bad = d.join("bad.satch");
    let refused = |bytes: &[u8]| {
        fs::write(&bad, bytes).unwrap();
        let r = Opened::open(&bad).and_then(|o| o.unpack(&d.join("bad"), "x86_64"));
        assert!(!d.join("bad").exists() || r.is_ok(), "leftovers");
        let _ = fs::remove_dir_all(d.join("bad"));
        r.is_err()
    };
    assert!(!refused(&good));
    let contents = 108 + u32::from_le_bytes(good[104..108].try_into().unwrap()) as usize;
    for i in 0..contents {
        let mut b = good.clone();
        b[i] ^= 1;
        assert!(refused(&b), "byte {i}");
    }
    for n in 0..good.len() {
        assert!(refused(&good[..n]), "cut at {n}");
    }
    assert!(refused(&[good.as_slice(), &zstd_like(&good[contents..])].concat()), "appended");
    fs::remove_dir_all(d).unwrap();
}

fn zstd_like(frame: &[u8]) -> Vec<u8> {
    frame.to_vec()
}

#[test]
fn bad_paths_cannot_be_packed() {
    let d = dir("paths");
    fs::write(d.join("f"), "x").unwrap();
    let key = load_or_create_key(&d.join("key")).unwrap();
    let m = Manifest::from_toml(TOML).unwrap();
    for p in ["../x", "/etc/passwd", "resources/../../x", "resources//x", "resources/./x", "bin/x86_64/other", "etc/x", "resources/a\nb", "resources", "resources/\u{202e}x"] {
        let files = vec![Input { path: "bin/x86_64/app".into(), source: d.join("f") }, Input { path: p.into(), source: d.join("f") }];
        assert!(pack(&m, files, &key, &d.join("x.satch")).is_err(), "{p:?}");
    }
    let files = ["bin/x86_64/app", "resources/a", "resources/a/b"].map(|p| Input { path: p.into(), source: d.join("f") });
    assert!(pack(&m, files.into(), &key, &d.join("x.satch")).is_err());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn manifests_that_mislead_are_refused() {
    let with = |a: &str, b: &str| Manifest::from_toml(&TOML.replace(a, b));
    assert!(with("com.example.hello", "com.man.settings").is_err());
    assert!(with("com.example.hello", "org.gnome.nautilus").is_err());
    assert!(with("com.example.hello", "../../x.y.z").is_err());
    assert!(with("\"Hello\"", "\"He\\u202Ello\"").is_err());
    assert!(with("\"Hello\"", "\"Hel\\nlo\"").is_err());
    assert!(with("1.0", "1.0-beta").is_err());
    assert!(with("version", "verison").unwrap_err().message.contains("line 3"));
}

#[test]
fn hosts() {
    let i = Internet { reason: "x".into(), hosts: vec!["*.example.com".into(), "a.org".into()] };
    assert!(i.covers("api.example.com") && i.covers("A.ORG.") && i.covers("a.b.example.com"));
    assert!(!i.covers("example.com") && !i.covers("badexample.com") && !i.covers(".example.com") && !i.covers("a.org.evil.net"));
}

#[test]
fn shortcuts_and_the_rest() {
    let with = |more: &str| Manifest::from_toml(&format!("{TOML}{more}"));
    let key = |k: &str| with(&format!("[permissions.shortcuts]\nreason = \"x\"\n[[shortcuts]]\nid = \"a\"\nname = \"A\"\nkeys = \"{k}\"\n"));
    assert!(key("<Super>t").is_ok() && key("<Ctrl><Alt>F5").is_ok());
    for k in ["t", "<Shift>t", "<Ctrl>c", "<Super>", "<Super><Super>t", "<Hyper>t", "<Super>t t"] {
        assert!(key(k).is_err(), "{k}");
    }
    assert!(with("[[shortcuts]]\nid = \"a\"\nname = \"A\"\nkeys = \"<Super>t\"\n").is_err());
    assert!(with("category = \"games\"\nopens = [\"md\"]\n[[actions]]\nid = \"new\"\nname = \"New\"\n").is_ok());
    assert!(with("category = \"x\"\n").is_err() && with("opens = [\".md\"]\n").is_err() && with("[[actions]]\nid = \"a;b\"\nname = \"New\"\n").is_err());
}

#[test]
fn only_man_corporation_signs_its_own() {
    let any = [7u8; 32];
    let make = |id: &str, more: &str| Manifest::from_toml(&format!("id=\"{id}\"\nname=\"A\"\nversion=\"1\"\ndeveloper=\"x\"\n{more}")).unwrap();
    assert!(make("com.example.a", "").check_signer(&any).is_ok());
    assert!(make("com.mancorporation.atelier", "").check_signer(&any).is_err());
    assert!(make("com.example.a", "[permissions.developer]\nreason=\"r\"").check_signer(&any).is_err());
}
