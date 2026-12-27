//! Windows. All of GTK 4 and libadwaita is here; MAN draws them in its own look.
pub use adw;
pub use gtk;
use adw::prelude::*;
use gtk::{gio, glib};

/// Opens the app's window with what `content` makes, and runs until it is closed.
pub fn run<W: IsA<gtk::Widget>>(title: &str, size: (i32, i32), content: impl Fn(&adw::ApplicationWindow) -> W + 'static) {
    let id = crate::id();
    glib::set_prgname(Some(&id));
    let app = adw::Application::new(Some(&id), gio::ApplicationFlags::NON_UNIQUE);
    let title = title.to_owned();
    app.connect_activate(move |app| {
        if let Ok((dark, _)) = crate::look() {
            app.style_manager().set_color_scheme(if dark { adw::ColorScheme::PreferDark } else { adw::ColorScheme::Default });
        }
        let window = adw::ApplicationWindow::builder().application(app).title(&title).default_width(size.0).default_height(size.1).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&content(&window)));
        window.set_content(Some(&view));
        window.present();
    });
    app.run_with_args::<&str>(&[]);
}

/// Does `work` beside the window, which stays alive, then gives its result to `done`.
pub fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        if let Ok(result) = gio::spawn_blocking(work).await {
            done(result);
        }
    });
}
