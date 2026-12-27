use gtk::prelude::*;

/// A window drawn in Atelier (a GTK `.ui` file).
///
/// ```no_run
/// use satchel::ui::{self, gtk::{self, prelude::*}, Design};
/// ui::run("Hello", (400, 300), |_| {
///     let d = Design::load(include_str!("window.ui"));
///     let button: gtk::Button = d.get("hello");
///     button.connect_clicked(|_| println!("Hello!"));
///     d.content()
/// });
/// ```
#[derive(Clone)]
pub struct Design(gtk::Builder);

impl Design {
    /// Stops the app with a readable message if the design is broken.
    pub fn load(ui: &str) -> Self {
        Self::read(ui, &crate::resource("")).unwrap_or_else(|e| panic!("The design cannot be read: {e}. How to fix it: open it in Atelier and save it again."))
    }

    /// Like `load`, with the pictures from this folder.
    pub fn read(ui: &str, resources: &std::path::Path) -> Result<Self, String> {
        super::init();
        let folder = gtk::glib::filename_to_uri(resources, None).map_err(|e| e.to_string())?;
        let b = gtk::Builder::new();
        b.add_from_string(&ui.replace("satchel-resource:", &format!("{}/", folder.trim_end_matches('/')))).map_err(|e| e.message().to_owned())?;
        Ok(Self(b))
    }

    /// The element with this name, as the kind of thing it is.
    pub fn get<T: IsA<gtk::glib::Object>>(&self, name: &str) -> T {
        match self.0.object::<gtk::glib::Object>(name) {
            None => panic!("There is no element named {name:?} in the design. How to fix it: check the name in Atelier."),
            Some(o) => {
                let is = o.type_().name();
                o.downcast().unwrap_or_else(|_| panic!("The element {name:?} is a {is}, not a {}.", T::static_type().name()))
            }
        }
    }

    /// The whole design.
    pub fn content(&self) -> gtk::Widget {
        self.get("content")
    }
}
