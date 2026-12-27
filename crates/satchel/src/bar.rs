//! The app's own pill in the MAN Bar, for something that is going on: a timer, a
//! download, a score. A click on it comes as [`crate::Event::Bar`].
use crate::{call, Result};
use serde_json::json;

/// ```no_run
/// satchel::bar::Pill::new("4:32").icon("alarm-symbolic").color("#26ea75").progress(0.4).show()?;
/// satchel::bar::clear()?;
/// # Ok::<(), satchel::Error>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct Pill {
    text: String,
    icon: String,
    color: String,
    progress: Option<f64>,
}

impl Pill {
    /// Up to 24 letters.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Self::default() }
    }
    /// One of the desktop's icons, like "alarm-symbolic"; without it, the app's own.
    pub fn icon(mut self, name: &str) -> Self {
        self.icon = name.into();
        self
    }
    /// The glow, like "#26ea75".
    pub fn color(mut self, hex: &str) -> Self {
        self.color = hex.into();
        self
    }
    /// How far it is, from 0 to 1.
    pub fn progress(mut self, part: f64) -> Self {
        self.progress = Some(part);
        self
    }
    /// Shows or changes it; false if the user turned the app's pill off.
    pub fn show(&self) -> Result<bool> {
        Ok(call(json!({ "call": "bar", "text": self.text, "icon": self.icon, "color": self.color, "progress": self.progress }))?.0 == true)
    }
}

pub fn clear() -> Result<()> {
    call(json!({ "call": "bar_clear" })).map(drop)
}
