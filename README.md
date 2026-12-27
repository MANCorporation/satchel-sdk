# Satchel SDK

Make apps for MAN, in Rust. An app is one file, `MyApp.satch`: people drag it into their
**Satchels** folder and it is in the launcher; they drag it out and it is gone.

```bash
satchel new MyApp       # a project with a working window
cd MyApp
satchel run             # opens it in its sandbox
satchel build           # makes build/MyApp.satch to share
satchel install         # puts it into your own Satchels folder
```

When something is wrong, `satchel` says where, what it means and how to fix it:

```text
Error: cannot assign twice to immutable variable `n`
  Where: src/main.rs, line 3, column 5
         n = 2;
  What it means: Values cannot be changed unless they are made with `let mut`.
  How to fix it: consider making this binding mutable: `mut`
```

## The project

| | |
|---|---|
| `satchel.toml` | who the app is, and what it may ask for |
| `src/main.rs` | the program |
| `resources/` | pictures and other files; `satchel::resource("cat.png")` finds them |
| `lib/x86_64/`, `lib/aarch64/` | extra libraries, if the app needs any |
| `icon.svg` | the icon (or `icon.png`), up to 1 MB |

```toml
id = "com.yourname.myapp"     # its own for ever; an update keeps it
name = "My App"
version = "1.0"
developer = "Your Name"
summary = "Shows the weather"
keywords = ["rain", "sun"]    # it is also found by these

[permissions.internet]
reason = "To load the weather"
hosts = ["api.example.com", "*.example.org"]   # leave out for any website

[permissions.notifications]
reason = "To tell you when it rains"
```

## What an app can do

| | |
|---|---|
| `satchel::allow(Permission::Internet)?` | asks the user, the first time; their answer is remembered |
| `satchel::web::text(url)?`, `json(url)?`, `post(url, &json)?` | the web (feature `web`); asks by itself |
| `satchel::notify(title, text)?` | a notification; asks by itself |
| `satchel::open_file(&["png"])?`, `save_file("name.txt")?` | the user chooses a file; you get its name and the open file |
| `satchel::open_url(url)?` | opens a web page in the browser, after the user agrees |
| `satchel::data_dir()` | the app's own folder, for anything it wants to keep |
| `satchel::look()?` | dark or light, and the accent colour |
| `satchel::ui` | windows: GTK 4 and libadwaita, in MAN's look (feature `ui`) |

These calls wait for the user. In an app with a window, put them in
`satchel::ui::background(work, done)` so that the window stays alive.

Other programs and libraries use the internet too, if they understand the usual
`https_proxy` setting; nearly all do. Anything but web traffic (games over UDP, servers)
does not work.

## The sandbox

Every app runs in it, also while you make it. There it has no network, no other programs,
no D-Bus and none of the user's files. It cannot become administrator or change the system.
MAN asks the questions, in its own windows that an app cannot draw over. Even with the
internet allowed, an app cannot reach the user's own computer or home network.

Not there yet: sound, microphone, camera, screen readers.

## Your key

The first `satchel build` makes your developer key and signs the app with it. An update has
to be signed with the same key, so **keep a copy safe and never share it**: `satchel key`
shows where it is.

## For tools

`satchel run`, `build` and `check` take `--json` and then print one JSON object per line:
`{"step": …}`, `{"finding": {error, message, file, line, column, code, meaning, fix, change}}`
or `{"problem": {message, fix}}`. `change` is an edit the compiler is sure about.

The file format is described in [`crates/satchel-format/src/lib.rs`](crates/satchel-format/src/lib.rs).
