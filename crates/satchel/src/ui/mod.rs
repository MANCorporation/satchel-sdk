//! Windows. All of GTK 4 and libadwaita is here; MAN draws them in its own look.
//!
//! - [`run`] opens the app's window.
//! - [`Design`] loads a window drawn in Atelier.
//! - [`glass`] has MAN's glass: tiles, pills and panes that blur what is behind them.
//! - [`Canvas`] places things exactly and keeps them in place when the window changes size.
mod canvas;
mod design;
pub mod glass;
pub use adw;
pub use canvas::{Canvas, CanvasChild, CanvasLayout};
pub use design::Design;
pub use gtk;
use adw::prelude::*;
use gtk::{gio, glib};

/// Prepares GTK for the designs and the glass; [`run`] does it by itself.
pub fn init() {
    adw::init().expect("a desktop");
    Canvas::ensure_type();
    CanvasLayout::ensure_type();
    glass::install();
}

thread_local!(static FOLLOWS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) });

/// The window is always Navy Glass, instead of light or dark as the user chose.
/// Call it before [`run`].
pub fn always_navy() {
    FOLLOWS.set(false);
}

fn wear(dark: bool) {
    adw::StyleManager::default().set_color_scheme(match (FOLLOWS.get(), dark) {
        (false, _) => adw::ColorScheme::ForceDark,
        (true, true) => adw::ColorScheme::PreferDark,
        (true, false) => adw::ColorScheme::Default,
    });
}

/// Light or dark and the font as the user chose, also when that changes. [`run`] does it by
/// itself; an app with windows of its own calls it once at the start.
pub fn follow() {
    let look = crate::look_all();
    wear(look["dark"] == true);
    if let (Some(f), Some(s)) = (look["font"].as_str().filter(|f| !f.is_empty()), gtk::Settings::default()) {
        s.set_gtk_font_name(Some(f));
    }
    events(|e| {
        if let crate::Event::Look { dark, .. } = e {
            wear(*dark);
        }
    });
}

/// Opens the app's window with what `content` makes, and runs until it is closed.
/// The window is light or dark as the desktop is, also when that changes (or see
/// [`always_navy`]), and comes forward when the app is
/// opened again.
pub fn run<W: IsA<gtk::Widget>>(title: &str, size: (i32, i32), content: impl Fn(&adw::ApplicationWindow) -> W + 'static) {
    let id = crate::id();
    glib::set_prgname(Some(&id));
    let app = adw::Application::new(Some(&id), gio::ApplicationFlags::NON_UNIQUE);
    let title = title.to_owned();
    app.connect_activate(move |app| {
        init();
        follow();
        let window = adw::ApplicationWindow::builder().application(app).title(&title).default_width(size.0).default_height(size.1).build();
        if !FOLLOWS.get() {
            window.add_css_class("satchel-navy");
        }
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&content(&window)));
        window.set_content(Some(&view));
        window.present();
        let w = window.downgrade();
        events(move |e| match e {
            crate::Event::Opened { .. } | crate::Event::Bar => {
                if let Some(w) = w.upgrade() {
                    w.present();
                }
            }
            _ => {}
        });
    });
    app.run_with_args::<&str>(&[]);
}

type Listener = Box<dyn Fn(&crate::Event)>;
thread_local!(static LISTENERS: std::cell::RefCell<Vec<Listener>> = const { std::cell::RefCell::new(Vec::new()) });

/// Calls `f` in the window's thread for everything that happens to the app: opened
/// again, its pill clicked, a shortcut pressed, Focus or the look changed.
pub fn events(f: impl Fn(&crate::Event) + 'static) {
    let first = LISTENERS.with_borrow_mut(|l| {
        l.push(Box::new(f));
        l.len() == 1
    });
    if !first {
        return;
    }
    let (tell, hear) = async_channel::unbounded();
    let _ = crate::events(move |e| {
        let _ = tell.send_blocking(e);
    });
    glib::spawn_future_local(async move {
        while let Ok(e) = hear.recv().await {
            LISTENERS.with_borrow(|l| l.iter().for_each(|f| f(&e)));
        }
    });
}

/// A camera picture for a `gtk::Picture`.
pub fn picture(frame: &crate::camera::Frame) -> gtk::gdk::MemoryTexture {
    let row = frame.width as usize * 3;
    gtk::gdk::MemoryTexture::new(frame.width as i32, frame.height as i32, gtk::gdk::MemoryFormat::R8g8b8, &glib::Bytes::from(&frame.rgb), row)
}

/// Does `work` beside the window, which stays alive, then gives its result to `done`.
pub fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        if let Ok(result) = gio::spawn_blocking(work).await {
            done(result);
        }
    });
}
