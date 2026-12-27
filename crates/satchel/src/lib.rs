//! Everything an app can ask of MAN.
//!
//! ```no_run
//! if satchel::allow(satchel::Permission::Notifications)? {
//!     satchel::notify("Tea is ready", "It has been four minutes.")?;
//! }
//! if let Some(mut picked) = satchel::open_file(&["txt"])? {
//!     let text = std::io::read_to_string(&mut picked.file)?;
//!     println!("{} has {} letters", picked.name, text.len());
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! An app runs in a sandbox: it has its own folder ([`data_dir`]) and the files
//! packed with it ([`resource`]). Everything else goes through this library, and
//! the user decides. The calls wait for the user's answer, so in an app with a
//! window use [`ui::background`] for them.
use rustix::net::{recvmsg, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{IoSliceMut, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

pub mod bar;
pub mod camera;
mod events;
pub mod plugin;
pub mod sound;
pub mod workshop;
#[cfg(feature = "ui")]
pub mod ui;
#[cfg(feature = "web")]
pub mod web;

pub use events::{events, next_file, shortcuts, Event};

/// What went wrong, and what to do about it.
#[derive(Debug, Clone)]
pub struct Error {
    pub message: String,
    pub fix: String,
}

impl Error {
    fn new(message: impl Into<String>, fix: impl Into<String>) -> Self {
        Self { message: message.into(), fix: fix.into() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.message, self.fix)
    }
}
impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Things the user is asked about. Each needs its part in satchel.toml, with the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Internet,
    Notifications,
    Microphone,
    Camera,
    /// Keys that work everywhere, listed as [[shortcuts]].
    Shortcuts,
}

impl Permission {
    fn name(self) -> &'static str {
        match self {
            Self::Internet => "internet",
            Self::Notifications => "notifications",
            Self::Microphone => "microphone",
            Self::Camera => "camera",
            Self::Shortcuts => "shortcuts",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Allowed,
    Denied,
    /// The user was not asked yet.
    Unasked,
    /// It is missing in satchel.toml.
    Undeclared,
}

/// A file the user chose. You get its name and the open file, never its path.
#[derive(Debug)]
pub struct Picked {
    pub name: String,
    pub file: File,
}

fn call(request: Value) -> Result<(Value, Option<File>)> {
    let outside = || Error::new("The app is not running as a Satchel.", "Start it with `satchel run`.");
    let lost = |e: std::io::Error| Error::new(format!("MAN did not answer: {e}."), "Close the app and open it again.");
    let path = std::env::var_os("SATCHEL_SOCKET").ok_or_else(outside)?;
    let mut s = UnixStream::connect(path).map_err(lost)?;
    s.write_all(format!("{request}\n").as_bytes()).map_err(lost)?;
    let (mut line, mut file) = (Vec::new(), None);
    while !line.ends_with(b"\n") {
        let mut buf = [0u8; 4096];
        let mut space = [std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut extra = RecvAncillaryBuffer::new(&mut space);
        let n = recvmsg(&s, &mut [IoSliceMut::new(&mut buf)], &mut extra, RecvFlags::CMSG_CLOEXEC).map_err(|e| lost(e.into()))?.bytes;
        for m in extra.drain() {
            if let RecvAncillaryMessage::ScmRights(fds) = m {
                file = fds.map(File::from).next().or(file);
            }
        }
        if n == 0 {
            return Err(lost(std::io::ErrorKind::UnexpectedEof.into()));
        }
        line.extend(&buf[..n]);
    }
    let mut v: Value = serde_json::from_slice(&line).map_err(|e| lost(e.into()))?;
    if let Some(e) = v["error"].as_str() {
        return Err(Error::new(e, v["fix"].as_str().unwrap_or_default()));
    }
    Ok((v["ok"].take(), file))
}

fn permission(call_name: &str, p: Permission) -> Result<Status> {
    Ok(match call(json!({ "call": call_name, "what": p.name() }))?.0.as_str() {
        Some("allowed") => Status::Allowed,
        Some("denied") => Status::Denied,
        Some("unasked") => Status::Unasked,
        _ => Status::Undeclared,
    })
}

/// Looks, without asking the user.
pub fn status(p: Permission) -> Result<Status> {
    permission("status", p)
}

/// Asks the user if they were not asked yet. Their answer is remembered; they can
/// change it in Settings.
pub fn allow(p: Permission) -> Result<bool> {
    match permission("request", p)? {
        Status::Undeclared => {
            let name = p.name();
            Err(Error::new(format!("The app does not list the permission `{name}`."), format!("Add [permissions.{name}] with a `reason` to satchel.toml.")))
        }
        s => Ok(s == Status::Allowed),
    }
}

/// Shows a notification; false if the user does not want them.
pub fn notify(title: &str, body: &str) -> Result<bool> {
    Ok(call(json!({ "call": "notify", "title": title, "body": body }))?.0 == true)
}

/// Opens a web page in the user's browser, after they agree.
pub fn open_url(url: &str) -> Result<bool> {
    Ok(call(json!({ "call": "open_url", "url": url }))?.0 == true)
}

fn picked((v, file): (Value, Option<File>)) -> Option<Picked> {
    Some(Picked { name: v.as_str()?.to_owned(), file: file? })
}

/// Lets the user choose a file to read. `types` are endings like `"png"`; empty: any.
/// `None` if they cancelled.
pub fn open_file(types: &[&str]) -> Result<Option<Picked>> {
    call(json!({ "call": "open_file", "types": types })).map(picked)
}

/// Lets the user choose where to save; write into the returned file.
pub fn save_file(name: &str) -> Result<Option<Picked>> {
    call(json!({ "call": "save_file", "name": name })).map(picked)
}

/// The user's choice of dark or light, and the accent colour's name.
pub fn look() -> Result<(bool, String)> {
    let v = call(json!({ "call": "look" }))?.0;
    Ok((v["dark"] == true, v["accent"].as_str().unwrap_or("blue").to_owned()))
}

#[cfg(feature = "ui")]
pub(crate) fn look_all() -> Value {
    call(json!({ "call": "look" })).map(|a| a.0).unwrap_or_default()
}

/// Is a Focus mode on? Then keep quiet. Changes come as [`Event::Focus`].
pub fn focus() -> Result<bool> {
    Ok(call(json!({ "call": "focus" }))?.0 == true)
}

/// The app's id from satchel.toml.
pub fn id() -> String {
    std::env::var("SATCHEL_ID").unwrap_or_else(|_| "com.example.app".into())
}

/// The app's own folder. It stays when the app is updated.
pub fn data_dir() -> PathBuf {
    std::env::var_os("SATCHEL_DATA").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default()
}

/// A file from the project's `resources` folder.
pub fn resource(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SATCHEL_RESOURCES").unwrap_or_else(|| "resources".into())).join(name)
}
