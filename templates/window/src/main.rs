use satchel::ui::{self, Design};
use satchel::ui::gtk::{self, prelude::*};

fn main() {
    ui::run("@NAME@", (480, 360), |_window| {
        // Drawn in Atelier: open window.ui to change it.
        let design = Design::load(include_str!("window.ui"));

        let title: gtk::Label = design.get("title");
        let hello: gtk::Button = design.get("hello");
        hello.connect_clicked(move |_| {
            title.set_label("Hello!");
        });

        design.content()
    });
}
