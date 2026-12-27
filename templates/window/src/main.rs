use satchel::ui::{self, adw, gtk};
use adw::prelude::*;

fn main() {
    ui::run("@NAME@", (420, 360), |_window| {
        let button = gtk::Button::builder().label("Say hello").halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).build();
        let page = adw::StatusPage::builder().title("@NAME@").description("Your new app for MAN.").child(&button).build();
        button.connect_clicked({
            let page = page.clone();
            move |_| page.set_description(Some("Hello!"))
        });
        page
    });
}
