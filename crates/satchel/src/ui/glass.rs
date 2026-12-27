//! MAN's Navy Glass, in the spirit of rust-glass: light bends at the edge of a pane,
//! splits a little into colours there, and what is behind it is frosted.
//!
//! Buttons, switches, fields and the window frame are glass by themselves on MAN. This
//! is for the app's own surfaces:
//!
//! - style classes for any widget: `glass` (a tile, white in light windows and navy in dark ones), `glass-clear`, `glass-accent`,
//!   `glass-pill`, and `glass-press` for things that give way when pressed;
//! - on a [`super::Canvas`] the class `glass-frost`, which blurs and bends whatever lies
//!   below it there;
//! - [`Pane`], which really blurs and bends what lies behind it.
//!
//! When the user turns Glass Effects off, both become solid navy by themselves.
use gtk::glib::{self, Properties};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, graphene, gsk};
use std::cell::{Cell, RefCell};

const CSS: &str = "
.glass, .glass-clear, .glass-accent, .glass-pill {
  color: var(--glass-fg);
  border-radius: 20px;
  padding: 14px;
  border: 1px solid var(--glass-line);
  border-top-color: var(--glass-rim);
  background-color: var(--glass-bg);
  background-image: linear-gradient(to bottom, var(--glass-shine), rgb(255 255 255 / 2%) 45%, transparent);
  box-shadow: inset 0 1px 0 var(--glass-top), inset 1px 0 0 rgb(255 90 110 / 14%), inset -1px 0 0 rgb(90 150 255 / 18%), inset 0 -1px 0 rgb(120 180 255 / 12%), 0 4px 14px var(--glass-drop);
}
.glass-clear { background-color: rgb(120 140 180 / 22%); color: inherit; }
.glass-accent { color: var(--accent-fg-color); background-color: color-mix(in srgb, var(--accent-bg-color) 82%, transparent); }
.glass-pill { border-radius: 999px; padding: 6px 16px; }
.glass-press { transition: transform 420ms cubic-bezier(0.34, 1.56, 0.64, 1), background-color 200ms ease-out; }
.glass-press:hover { background-color: var(--glass-hover); }
.glass-press:active { transform: scale(0.96, 0.93); transition: transform 90ms ease-out; }
glasspane, .glass-frost { color: var(--glass-fg); }
";
const DARK: &str = ":root { --glass-fg: white; --glass-bg: rgb(26 34 54 / 92%); --glass-hover: rgb(44 56 88 / 92%); --glass-line: rgb(255 255 255 / 14%); --glass-rim: rgb(255 255 255 / 38%); --glass-shine: rgb(255 255 255 / 13%); --glass-top: rgb(255 255 255 / 20%); --glass-drop: rgb(0 0 0 / 22%); }";
const LIGHT: &str = ":root { --glass-fg: #1c2540; --glass-bg: rgb(238 243 252 / 92%); --glass-hover: rgb(225 233 248 / 95%); --glass-line: rgb(24 44 96 / 12%); --glass-rim: rgb(255 255 255); --glass-shine: rgb(255 255 255 / 80%); --glass-top: rgb(255 255 255); --glass-drop: rgb(24 44 96 / 14%); }";

/// Navy Glass for the whole window, where the desktop does not bring its own.
const NAVY: &str = "
window.background { background: linear-gradient(165deg, #22304f, #141f3a 60%, #1a2747); color: #eaf0ff; }
headerbar { background: transparent; box-shadow: none; }
button:not(:checked):not(.suggested-action):not(.destructive-action):not(.flat):not(.glass):not(.glass-clear):not(.glass-accent) { background-color: rgb(255 255 255 / 10%); box-shadow: inset 0 1px 0 rgb(255 255 255 / 22%), inset 1px 0 0 rgb(255 90 110 / 10%), inset -1px 0 0 rgb(90 150 255 / 14%); }
button { transition: transform 420ms cubic-bezier(0.34, 1.56, 0.64, 1), background-color 200ms ease-out; }
button:active { transform: scale(0.96, 0.94); transition: transform 90ms ease-out; }
entry, spinbutton, .card, .boxed-list { background-color: rgb(255 255 255 / 8%); }
popover > contents, dialog.background, .dialog { background-color: #1c2948; }
";

/// The same on MAN, where the desktop draws the glass frame: for `ui::always_navy`.
const NAVY_ON_MAN: &str = "
window.satchel-navy.background { color: #eaf0ff; }
window.satchel-navy.background > * { --man-frame: rgb(14 22 40 / 62%); --man-panel-bg: rgb(22 34 63); --man-panel-edge: rgb(255 255 255 / 9%); --man-panel-shadow: rgb(0 0 0 / 30%); --view-bg-color: rgb(30 43 76); --card-bg-color: rgb(255 255 255 / 8%); --popover-bg-color: #1c2948; --dialog-bg-color: #1c2948; }
";

/// Does MAN's own glass style this app?
pub fn on_man() -> bool {
    std::fs::read_to_string(glib::user_config_dir().join("gtk-4.0/gtk.css")).is_ok_and(|c| c.contains("MAN Glass: begin"))
}

/// Adds the style classes. `ui::run` and `Design` do it by themselves.
pub fn install() {
    thread_local!(static DONE: Cell<bool> = const { Cell::new(false) });
    if DONE.replace(true) {
        return;
    }
    let p = gtk::CssProvider::new();
    let man = on_man();
    let navy = !man && !super::FOLLOWS.get();
    p.load_from_string(&if navy { format!("{NAVY}{CSS}") } else { format!("{CSS}{NAVY_ON_MAN}") });
    if navy {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    }
    let colors = gtk::CssProvider::new();
    if let Some(d) = gdk::Display::default() {
        for p in [&p, &colors] {
            gtk::style_context_add_provider_for_display(&d, p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
    }
    let look = move |s: &adw::StyleManager| colors.load_from_string(if s.is_dark() { DARK } else { LIGHT });
    look(&adw::StyleManager::default());
    adw::StyleManager::default().connect_dark_notify(look);
}

/// Did the user leave Glass Effects on? MAN's style file says so.
pub fn on() -> bool {
    thread_local!(static ON: Cell<Option<bool>> = const { Cell::new(None) });
    ON.get().unwrap_or_else(|| {
        let css = std::fs::read_to_string(glib::user_config_dir().join("gtk-4.0/gtk.css")).unwrap_or_default();
        // MAN's block without its liquid layer means: glass off. No block: not on MAN.
        let on = !css.contains("MAN Glass: begin") || css.contains("cubic-bezier(0.34, 1.56, 0.64, 1)");
        ON.set(Some(on));
        on
    })
}

fn color(r: u8, g: u8, b: u8, a: f32) -> gdk::RGBA {
    gdk::RGBA::new(r as f32 / 255., g as f32 / 255., b as f32 / 255., a)
}

/// Draws a pane of glass at `area` over what `behind` draws.
pub(super) fn draw(s: &gtk::Snapshot, area: graphene::Rect, radius: f32, frost: f64, behind: impl Fn(&gtk::Snapshot)) {
    if area.width() <= 1. || area.height() <= 1. {
        return;
    }
    let radius = radius.min(area.width() / 2.).min(area.height() / 2.);
    let shape = gsk::RoundedRect::from_rect(area, radius);
    let (glass, dark) = (on(), adw::StyleManager::default().is_dark());
    s.append_outset_shadow(&shape, &color(0, 0, 0, if dark { 0.32 } else { 0.16 }), 0., 8., 0., 26.);
    s.push_rounded_clip(&shape);
    if glass {
        // The rim is a lens: what is behind it looks nearer and only softly frosted.
        let (cx, cy) = (area.x() + area.width() / 2., area.y() + area.height() / 2.);
        s.save();
        s.translate(&graphene::Point::new(cx, cy));
        s.scale(1.09, 1.09);
        s.translate(&graphene::Point::new(-cx, -cy));
        s.push_blur(frost / 5.);
        behind(s);
        s.pop();
        s.restore();
        let rim = (radius * 0.42).clamp(4., 12.);
        let inside = graphene::Rect::new(area.x() + rim, area.y() + rim, (area.width() - 2. * rim).max(1.), (area.height() - 2. * rim).max(1.));
        s.push_rounded_clip(&gsk::RoundedRect::from_rect(inside, (radius - rim).max(0.)));
        s.push_blur(frost);
        behind(s);
        s.pop();
        s.pop();
    }
    s.append_color(&match (glass, dark) {
        (true, true) => color(14, 22, 40, 0.46),
        (true, false) => color(255, 255, 255, 0.56),
        (false, true) => color(26, 34, 54, 1.),
        (false, false) => color(238, 243, 252, 1.),
    }, &area);
    let stop = |o, a| gsk::ColorStop::new(o, color(255, 255, 255, a));
    let at = |y| graphene::Point::new(area.x(), area.y() + y);
    s.append_linear_gradient(&area, &at(0.), &at(area.height()), &[stop(0., 0.15), stop(0.35, 0.05), stop(1., 0.)]);
    s.pop();
    // Red bends more than blue: a thin coloured fringe left and right.
    if glass {
        s.append_inset_shadow(&shape, &color(255, 90, 110, 0.30), 1.5, 0., 0., 1.5);
        s.append_inset_shadow(&shape, &color(90, 150, 255, 0.36), -1.5, 0., 0., 1.5);
    }
    s.append_inset_shadow(&shape, &color(255, 255, 255, 0.42), 0., 1., 0., 0.);
    let edge = color(255, 255, 255, 0.16);
    s.append_border(&shape, &[1.; 4], &[edge; 4]);
}

mod imp {
    use super::*;

    #[derive(Properties)]
    #[properties(wrapper_type = super::Pane)]
    pub struct Pane {
        /// What is seen through the glass; it fills the whole widget.
        #[property(get, set = Self::set_behind, nullable)]
        behind: RefCell<Option<gtk::Widget>>,
        /// What is on the glass; its `halign`, `valign` and margins place the pane.
        #[property(get, set = Self::set_content, nullable)]
        content: RefCell<Option<gtk::Widget>>,
        #[property(get, set = Self::set_radius, minimum = 0, maximum = 200, default = 24)]
        radius: Cell<i32>,
        /// How frosted it is, in pixels.
        #[property(get, set = Self::set_frost, minimum = 0, maximum = 100, default = 22)]
        frost: Cell<i32>,
    }
    impl Default for Pane {
        fn default() -> Self {
            Self { behind: RefCell::default(), content: RefCell::default(), radius: Cell::new(24), frost: Cell::new(22) }
        }
    }
    impl Pane {
        fn swap(&self, slot: &RefCell<Option<gtk::Widget>>, w: Option<gtk::Widget>, below: bool) {
            if let Some(old) = slot.take() {
                old.unparent();
            }
            if let Some(w) = &w {
                if below { w.insert_after(&*self.obj(), gtk::Widget::NONE) } else { w.insert_before(&*self.obj(), gtk::Widget::NONE) }
            }
            slot.replace(w);
            self.obj().queue_resize();
        }
        fn set_behind(&self, w: Option<gtk::Widget>) {
            self.swap(&self.behind, w, true);
        }
        fn set_content(&self, w: Option<gtk::Widget>) {
            self.swap(&self.content, w, false);
        }
        fn set_radius(&self, v: i32) {
            self.radius.set(v);
            self.obj().queue_draw();
        }
        fn set_frost(&self, v: i32) {
            self.frost.set(v);
            self.obj().queue_draw();
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Pane {
        const NAME: &'static str = "SatchelGlassPane";
        type Type = super::Pane;
        type ParentType = gtk::Widget;
        fn class_init(c: &mut Self::Class) {
            c.set_layout_manager_type::<gtk::BinLayout>();
            c.set_css_name("glasspane");
        }
    }
    #[glib::derived_properties]
    impl ObjectImpl for Pane {
        fn dispose(&self) {
            for slot in [&self.behind, &self.content] {
                if let Some(w) = slot.take() {
                    w.unparent();
                }
            }
        }
    }

    impl WidgetImpl for Pane {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            let (behind, content) = (self.behind.borrow().clone(), self.content.borrow().clone());
            if let Some(b) = &behind {
                me.snapshot_child(b, s);
            }
            let Some(content) = content else { return };
            if let Some(area) = content.compute_bounds(&*me) {
                super::draw(s, area, self.radius.get() as f32, self.frost.get() as f64, |s| {
                    if let Some(b) = &behind {
                        me.snapshot_child(b, s);
                    }
                });
            }
            me.snapshot_child(&content, s);
        }
    }
}

glib::wrapper! {
    /// A pane of glass over something.
    ///
    /// ```no_run
    /// # use satchel::ui::{glass, gtk::{self, prelude::*}};
    /// let photo = gtk::Picture::for_filename(satchel::resource("sea.jpg"));
    /// let words = gtk::Label::builder().label("The sea").valign(gtk::Align::End).margin_bottom(20).build();
    /// let pane = glass::Pane::new(&photo, &words);
    /// ```
    pub struct Pane(ObjectSubclass<imp::Pane>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Pane {
    pub fn new(behind: &impl IsA<gtk::Widget>, content: &impl IsA<gtk::Widget>) -> Self {
        install();
        glib::Object::builder().property("behind", behind.as_ref()).property("content", content.as_ref()).build()
    }
}
