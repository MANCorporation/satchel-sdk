//! `satchel.toml`: who the app is and what it asks for.
use crate::{Problem, Result};
use serde::{Deserialize, Serialize};

/// The newest SDK level this code knows.
const API: u32 = 1;

/// Names only the system itself may use, so an app cannot pass as part of it.
pub const RESERVED: &[&str] = &["com.man.", "org.gnome.", "org.freedesktop."];
/// Names of apps by MAN Corporation: only with its signature.
pub const OWN: &str = "com.mancorporation.";
/// The public half of the key MAN Corporation signs its Satchels with.
const OWN_KEY: [u8; 32] = [
    0x91, 0xb7, 0xc5, 0x73, 0x2d, 0xc1, 0x15, 0x35, 0xb8, 0x8b, 0x76, 0xc2, 0xc9, 0x51, 0x60, 0x02,
    0x35, 0xbd, 0xaa, 0xcb, 0xf7, 0xe2, 0xc4, 0x0e, 0x31, 0xff, 0xd4, 0x31, 0x53, 0x99, 0x32, 0xe4,
];

/// Did MAN Corporation itself sign it?
pub fn is_own(key: &[u8; 32]) -> bool {
    // The runtime's tests sign with a key of their own; a finished program never looks there.
    #[cfg(debug_assertions)]
    if std::env::var("SATCHEL_TEST_OWN_KEY").is_ok_and(|k| k == key.iter().map(|b| format!("{b:02x}")).collect::<String>()) {
        return true;
    }
    *key == OWN_KEY
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// SDK level the app was made for.
    #[serde(default = "api")]
    pub api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub developer: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub website: String,
    /// Words the app is also found by in the launcher.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// The launcher's group: one of CATEGORIES.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    /// Kinds of files it opens: endings without the dot, like "md".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shortcuts: Vec<Shortcut>,
    /// "atelier": not an app of its own but a plugin for Atelier.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plugin: String,
    #[serde(default)]
    pub permissions: Permissions,
}

fn api() -> u32 {
    API
}

/// What the app may ask the user for. Listing something here does not grant it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internet: Option<Internet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notifications: Option<Reason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<Reason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<Reason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcuts: Option<Reason>,
    /// Making apps: the folder Atelier in the user's home, and running what is in it. Only
    /// for MAN Corporation's own tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub developer: Option<Reason>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Internet {
    /// Shown in the question.
    pub reason: String,
    /// Only these addresses ("example.com", "*.example.com"); empty: any.
    #[serde(default)]
    pub hosts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reason {
    pub reason: String,
}

/// Something the launcher and the icon's menu offer, like "New Note".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub id: String,
    pub name: String,
}

/// A key that works everywhere while the app is open.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    pub id: String,
    pub name: String,
    /// Like "<Super><Shift>t".
    pub keys: String,
}

/// The launcher's groups.
pub const CATEGORIES: &[(&str, &str)] =
    &[("social", "Network;InstantMessaging;"), ("creativity", "Graphics;AudioVideo;"), ("productivity", "Office;"), ("games", "Game;"), ("utilities", "Utility;"), ("development", "Development;")];

/// Text people see in system windows: one line, nothing invisible or reordering.
fn text(what: &str, s: &str, max: usize, required: bool) -> Result<()> {
    if required && s.trim().is_empty() {
        return Err(Problem::new(format!("`{what}` is empty."), format!("Write it in satchel.toml, like {what} = \"…\".")));
    }
    if s.chars().count() > max {
        return Err(Problem::new(format!("`{what}` is too long."), format!("Use at most {max} characters.")));
    }
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
    };
    if s.chars().any(odd) || s.trim() != s {
        return Err(Problem::new(
            format!("`{what}` has invisible characters, or spaces at its start or end."),
            "Type the text again by hand.",
        ));
    }
    Ok(())
}

pub fn check_id(id: &str) -> Result<()> {
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_lowercase()) && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    if id.len() > 100 || id.split('.').count() < 3 || !id.split('.').all(part) {
        return Err(Problem::new(
            format!("The id {id:?} is not valid."),
            "Use small letters and digits in at least three parts with dots, like com.yourname.myapp.",
        ));
    }
    if let Some(r) = RESERVED.iter().find(|r| id.starts_with(**r)) {
        return Err(Problem::new(format!("Ids starting with {r} belong to the system."), "Start the id with your own name, like com.yourname.myapp."));
    }
    Ok(())
}

fn check_host(host: &str) -> Result<()> {
    let name = host.strip_prefix("*.").unwrap_or(host);
    let label = |l: &str| !l.is_empty() && l.len() < 64 && l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if name.len() > 253 || !name.contains('.') || !name.split('.').all(label) {
        return Err(Problem::new(
            format!("{host:?} in permissions.internet.hosts is not an address."),
            "Write only the name, like \"api.example.com\" or \"*.example.com\", without https:// or a path.",
        ));
    }
    Ok(())
}

impl Manifest {
    pub fn from_toml(source: &str) -> Result<Self> {
        let m: Self = toml::from_str(source).map_err(|e| {
            let line = e.span().map(|s| source[..s.start.min(source.len())].matches('\n').count() + 1);
            let place = line.map(|l| format!("satchel.toml, line {l}: ")).unwrap_or_default();
            Problem::new(format!("{place}{}", e.message().trim()), "Compare the line with the example in the guide (satchel.toml).")
        })?;
        m.check()?;
        Ok(m)
    }

    pub fn check(&self) -> Result<()> {
        if self.api == 0 || self.api > API {
            return Err(Problem::new(format!("This app needs Satchel level {}; this computer has {API}.", self.api), "Update MAN, or lower `api`."));
        }
        check_id(&self.id)?;
        text("name", &self.name, 40, true)?;
        text("developer", &self.developer, 60, true)?;
        text("summary", &self.summary, 120, false)?;
        text("website", &self.website, 200, false)?;
        if !self.website.is_empty() && !self.website.starts_with("https://") {
            return Err(Problem::new("`website` has to start with https://.", "Write the whole address, like https://example.com."));
        }
        let v = &self.version;
        if v.len() > 30 || v.split('.').count() > 4 || !v.split('.').all(|p| !p.is_empty() && p.len() < 10 && p.bytes().all(|b| b.is_ascii_digit())) {
            return Err(Problem::new(format!("The version {v:?} is not valid."), "Use numbers with dots, like 1.0 or 1.2.3."));
        }
        if self.keywords.len() > 20 {
            return Err(Problem::new("There are more than 20 keywords.", "Keep the most useful ones."));
        }
        for k in &self.keywords {
            text("keywords", k, 30, true)?;
        }
        if let Some(i) = &self.permissions.internet {
            text("permissions.internet.reason", &i.reason, 120, true)?;
            i.hosts.iter().try_for_each(|h| check_host(h))?;
        }
        let p = &self.permissions;
        for (name, r) in [("notifications", &p.notifications), ("microphone", &p.microphone), ("camera", &p.camera), ("shortcuts", &p.shortcuts), ("developer", &p.developer)] {
            if let Some(r) = r {
                text(&format!("permissions.{name}.reason"), &r.reason, 120, true)?;
            }
        }
        if !self.category.is_empty() && !CATEGORIES.iter().any(|(c, _)| *c == self.category) {
            let all: Vec<_> = CATEGORIES.iter().map(|(c, _)| *c).collect();
            return Err(Problem::new(format!("There is no category {:?}.", self.category), format!("Use one of: {}.", all.join(", "))));
        }
        if self.opens.len() > 30 || !self.opens.iter().all(|e| !e.is_empty() && e.len() < 20 && e.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())) {
            return Err(Problem::new("`opens` is not valid.", "List endings in small letters without the dot, like [\"md\", \"txt\"]."));
        }
        if self.actions.len() > 10 || self.shortcuts.len() > 10 {
            return Err(Problem::new("There are more than 10 actions or shortcuts.", "Keep the most useful ones."));
        }
        let names = self.actions.iter().map(|a| (&a.id, &a.name)).chain(self.shortcuts.iter().map(|s| (&s.id, &s.name)));
        for (id, name) in names {
            if id.is_empty() || id.len() > 40 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err(Problem::new(format!("The id {id:?} is not valid."), "Use letters, digits and -, like new-note."));
            }
            text("name of an action or shortcut", name, 40, true)?;
        }
        for s in &self.shortcuts {
            check_keys(&s.keys)?;
        }
        if !self.shortcuts.is_empty() && p.shortcuts.is_none() {
            return Err(Problem::new("The app has shortcuts but does not ask for them.", "Add [permissions.shortcuts] with a `reason`."));
        }
        if !matches!(self.plugin.as_str(), "" | "atelier") {
            return Err(Problem::new(format!("There are no plugins for {:?}.", self.plugin), "Use plugin = \"atelier\", or remove the line."));
        }
        Ok(())
    }
}

impl Manifest {
    /// Some things only MAN Corporation's signature opens.
    pub fn check_signer(&self, key: &[u8; 32]) -> Result<()> {
        if is_own(key) {
            return Ok(());
        }
        if self.id.starts_with(OWN) {
            return Err(Problem::new(format!("Ids starting with {OWN} belong to MAN Corporation."), "Start the id with your own name, like com.yourname.myapp."));
        }
        if self.permissions.developer.is_some() {
            return Err(Problem::new("Only MAN Corporation's own tools may ask for `developer`.", "Remove [permissions.developer] from satchel.toml."));
        }
        Ok(())
    }
}

/// Typing must stay typing: a global key needs Super, or two of Ctrl, Alt and Shift.
fn check_keys(keys: &str) -> Result<()> {
    let bad = |why: &str| Err(Problem::new(format!("The shortcut {keys:?} {why}."), "Write it like \"<Super><Shift>t\" or \"<Ctrl><Alt>F5\"."));
    let (mut rest, mut mods) = (keys, Vec::new());
    while let Some((m, r)) = rest.strip_prefix('<').and_then(|r| r.split_once('>')) {
        if !["Super", "Ctrl", "Alt", "Shift"].contains(&m) || mods.contains(&m) {
            return bad("is not understood");
        }
        mods.push(m);
        rest = r;
    }
    if rest.is_empty() || rest.len() > 20 || !rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return bad("has no key at its end");
    }
    if !mods.contains(&"Super") && mods.len() < 2 {
        return bad("would get in the way of typing");
    }
    Ok(())
}

impl Internet {
    /// Is this address one the app named?
    pub fn covers(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        self.hosts.is_empty()
            || self.hosts.iter().any(|h| match h.strip_prefix("*.") {
                Some(base) => host.strip_suffix(base).is_some_and(|rest| rest.len() > 1 && rest.ends_with('.')),
                None => host == *h,
            })
    }
}
