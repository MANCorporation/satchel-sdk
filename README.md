# Satchel SDK

Make apps for MAN, in Rust. An app is one file, `MyApp.satch`: people drag it into their
**Satchels** folder and it is in the launcher; they drag it out and it is gone.

Download [satchel-sdk_amd64.deb](https://github.com/MANCorporation/satchel-sdk/releases/latest/download/satchel-sdk_amd64.deb)
and open it. It needs MAN 10 TEST 14 or newer, which is not out yet, on a PC with an Intel or AMD
processor. If you would rather draw your windows and press a button, use
[Atelier](https://github.com/MANCorporation/atelier); the SDK is already in it.

```bash
satchel setup           # once: gets Rust
satchel new MyApp       # a project with a working window (--plain, --plugin)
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
| `icon.png` | the icon, best 512 × 512 (or `icon.svg`), up to 1 MB |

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

[permissions.notifications]     # also: microphone, camera, shortcuts
reason = "To tell you when it rains"

[[shortcuts]]                 # keys that work everywhere
id = "refresh"
name = "Load again"
keys = "<Super><Shift>r"

[[actions]]                   # in the launcher, by name
id = "tomorrow"
name = "Tomorrow's Weather"
```

`category` puts the app into a group, and `opens = ["txt"]` offers it for those files.
[Atelier](https://github.com/MANCorporation/atelier) has a form for all of this.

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
| `satchel::bar::Pill::new("4:32").progress(0.4).show()?` | the app's own pill in the MAN Bar |
| `satchel::sound::player(rate, channels)?`, `play_wav(bytes)?` | sound |
| `satchel::sound::microphone(rate)?`, `camera::open(640, 480)?` | what they hear and see; asks by itself |
| `satchel::shortcuts()?` | turns the keys on; asks by itself |
| `satchel::focus()?` | is a Focus mode on? Then keep quiet |
| `satchel::events(f)?`, `ui::events(f)` | opened again, an action, a key, the pill, Focus, the look |
| `satchel::next_file()?` | the files the user opened with the app |
| `satchel::ui` | windows: GTK 4 and libadwaita (feature `ui`) |

[`examples/showcase`](examples/showcase) uses every one of them.

These calls wait for the user. In an app with a window, put them in
`satchel::ui::background(work, done)` so that the window stays alive.

Other programs and libraries use the internet too, if they understand the usual
`https_proxy` setting; nearly all do. Anything but web traffic (games over UDP, servers)
does not work.

## Glass

Windows, buttons and fields are glass by themselves, light or dark as the user chose
(`ui::always_navy()` makes a window Navy Glass always). For the rest there are style classes:
`glass`, `glass-clear`, `glass-accent`, `glass-pill`, and `glass-press` for things that spring back.
`glass-frost` on a `ui::Canvas` and the widget `ui::glass::Pane` really blur and bend what lies
behind them. If the user turns glass off in Settings, they become plain by themselves.

`ui::Design` loads windows drawn in Atelier, and `ui::Canvas` holds things at exact places that
still follow the window when it changes size.

## The sandbox

Every app runs in it, also while you make it. There it has no network, no other programs,
no D-Bus and none of the user's files. It cannot become administrator or change the system.
MAN asks the questions, in its own windows that an app cannot draw over. Even with the
internet allowed, an app cannot reach the user's own computer or home network.

## Your key

The first `satchel build` makes your developer key and signs the app with it. An update has
to be signed with the same key, so **keep a copy safe and never share it**: `satchel key`
shows where it is.

## Plugins for Atelier

`satchel new MyPlugin --plugin` makes one; see `satchel::plugin`.

## For tools

`satchel run`, `build` and `check` take `--json` and then print one JSON object per line:
`{"step": …}`, `{"finding": {error, message, file, line, column, code, meaning, fix, change}}`
or `{"problem": {message, fix}}`. `change` is an edit the compiler is sure about.

The file format is described in [`crates/satchel-format/src/lib.rs`](crates/satchel-format/src/lib.rs).
