//! Everything a Satchel can do, on one window.
use satchel::ui::{self, adw, glass, gtk};
use satchel::{bar::Pill, camera, sound, web, Event, Permission};
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::io::{Read, Write};
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone)]
struct App {
    title: gtk::Label,
    text: gtk::Label,
    picture: gtk::Picture,
    timer: Rc<Cell<u32>>,
    camera_on: Rc<RefCell<Option<async_stop::Stop>>>,
}

/// Lets a background loop be stopped by dropping something.
mod async_stop {
    use std::sync::{Arc, Weak};
    pub struct Stop(#[allow(dead_code)] Arc<()>);
    pub struct Running(Weak<()>);
    pub fn pair() -> (Stop, Running) {
        let a = Arc::new(());
        let w = Arc::downgrade(&a);
        (Stop(a), Running(w))
    }
    impl Running {
        pub fn yes(&self) -> bool {
            self.0.strong_count() > 0
        }
    }
}

impl App {
    fn say(&self, title: &str, text: &str) {
        self.title.set_label(title);
        self.text.set_label(text);
    }

    fn fail(&self, e: satchel::Error) {
        self.say(&e.message, &e.fix);
    }

    /// Ten seconds, shown in the MAN Bar.
    fn start_timer(&self) {
        if self.timer.replace(10) > 0 {
            return;
        }
        let me = self.clone();
        let tick = move || {
            let left = me.timer.get();
            me.say(&format!("0:{left:02}"), "Also in the MAN Bar.");
            ui::background(move || if left > 0 { Pill::new(format!("0:{left:02}")).icon("alarm-symbolic").color("#26ea75").progress(1.0 - left as f64 / 10.0).show().map(drop) } else { satchel::bar::clear() }, |_| ());
            if left == 0 {
                me.say("Done", "Ten seconds are over.");
                ui::background(|| satchel::focus().and_then(|quiet| if quiet { Ok(false) } else { satchel::notify("The timer is done", "Ten seconds are over.") }), |_| ());
                me.beep();
                return glib::ControlFlow::Break;
            }
            me.timer.set(left - 1);
            glib::ControlFlow::Continue
        };
        let _ = tick();
        glib::timeout_add_local(Duration::from_secs(1), tick);
    }

    fn beep(&self) {
        let me = self.clone();
        ui::background(
            || {
                let rate = 48000;
                let wave: Vec<i16> = (0..rate / 2).map(|i| { let t = i as f32 / rate as f32; ((t * 660.0 * std::f32::consts::TAU).sin() * (1.0 - t * 2.0).max(0.0) * 9000.0) as i16 }).collect();
                sound::player(rate as u32, 1)?.play(&wave)
            },
            move |r| if let Err(e) = r { me.fail(e) },
        );
    }

    fn listen(&self) {
        let me = self.clone();
        ui::background(
            || {
                let Some(mut m) = sound::microphone(16000)? else { return Ok(None) };
                let mut s = vec![0i16; 16000];
                m.listen(&mut s)?;
                Ok(Some(s.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f64 / 327.68))
            },
            move |r| match r {
                Ok(Some(loud)) => me.say(&format!("{loud:.0} %"), "That is how loud the last second was."),
                Ok(None) => me.say("Not allowed", "You can change it in Settings."),
                Err(e) => me.fail(e),
            },
        );
    }

    fn show_camera(&self) {
        if self.camera_on.take().is_some() {
            self.picture.set_paintable(gtk::gdk::Paintable::NONE);
            return self.say("Camera", "It is off again.");
        }
        let (stop, running) = async_stop::pair();
        self.camera_on.replace(Some(stop));
        let (send, frames) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            if let Ok(Some(c)) = camera::open(320, 240) {
                for f in c {
                    if !running.yes() || send.send(f).is_err() {
                        return;
                    }
                }
            }
        });
        let me = self.clone();
        glib::timeout_add_local(Duration::from_millis(40), move || match frames.try_recv() {
            Ok(f) => {
                me.picture.set_paintable(Some(&ui::picture(&f)));
                me.say("Camera", "Press again to turn it off.");
                glib::ControlFlow::Continue
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(_) => glib::ControlFlow::Break,
        });
    }

    fn read(&self, p: Result<Option<satchel::Picked>, satchel::Error>) {
        match p {
            Ok(Some(mut p)) => {
                let mut t = String::new();
                let _ = (&mut p.file).take(300).read_to_string(&mut t);
                self.say(&p.name, &t);
            }
            Ok(None) => {}
            Err(e) => self.fail(e),
        }
    }
}

fn main() {
    ui::run("Showcase", (900, 620), |_| {
        let label = |class: &str| gtk::Label::builder().css_classes([class]).wrap(true).justify(gtk::Justification::Center).build();
        let app = App { title: label("title-1"), text: label("body"), picture: gtk::Picture::builder().height_request(0).content_fit(gtk::ContentFit::Contain).build(), timer: Rc::default(), camera_on: Rc::default() };
        app.say("Showcase", "Everything a Satchel can do.");

        let grid = gtk::Grid::builder().row_spacing(10).column_spacing(10).column_homogeneous(true).margin_top(12).build();
        let n = Cell::new(0);
        let add = |name: &str, icon: &str, f: Box<dyn Fn(&App)>| {
            let face = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
            face.append(&gtk::Image::from_icon_name(icon));
            face.append(&gtk::Label::new(Some(name)));
            let b = gtk::Button::builder().child(&face).css_classes(["glass-clear", "glass-press"]).build();
            let a = app.clone();
            b.connect_clicked(move |_| f(&a));
            grid.attach(&b, n.get() % 3, n.get() / 3, 1, 1);
            n.set(n.get() + 1);
        };
        add("Timer", "alarm-symbolic", Box::new(App::start_timer));
        add("Sound", "audio-volume-high-symbolic", Box::new(App::beep));
        add("Microphone", "audio-input-microphone-symbolic", Box::new(App::listen));
        add("Camera", "camera-photo-symbolic", Box::new(App::show_camera));
        add("Internet", "network-wireless-symbolic", Box::new(|a| {
            let me = a.clone();
            ui::background(|| web::json("https://en.wikipedia.org/api/rest_v1/page/random/summary"), move |r| match r {
                Ok(v) => me.say(v["title"].as_str().unwrap_or("?"), v["extract"].as_str().unwrap_or("")),
                Err(e) => me.fail(e),
            });
        }));
        add("Open a File", "document-open-symbolic", Box::new(|a| {
            let me = a.clone();
            ui::background(|| satchel::open_file(&["txt", "md"]), move |p| me.read(p));
        }));
        add("Save a File", "document-save-symbolic", Box::new(|a| {
            let me = a.clone();
            ui::background(|| satchel::save_file("hello.txt"), move |p| match p {
                Ok(Some(mut p)) => me.say(&p.name, if p.file.write_all(b"Hello from a Satchel!\n").is_ok() { "Saved." } else { "Not saved." }),
                Ok(None) => {}
                Err(e) => me.fail(e),
            });
        }));
        add("Shortcut", "input-keyboard-symbolic", Box::new(|a| {
            let me = a.clone();
            ui::background(satchel::shortcuts, move |r| match r {
                Ok(true) => me.say("Super + Shift + Y", "Now starts the timer from anywhere."),
                Ok(false) => me.say("Not allowed", "You can change it in Settings."),
                Err(e) => me.fail(e),
            });
        }));
        add("Permissions", "security-high-symbolic", Box::new(|a| {
            let me = a.clone();
            ui::background(
                || [Permission::Internet, Permission::Notifications, Permission::Microphone, Permission::Camera, Permission::Shortcuts].map(|p| format!("{p:?}: {}", satchel::status(p).map_or("?".into(), |s| format!("{s:?}")))).join("\n"),
                move |t| me.say("What you decided", &t),
            );
        }));

        let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(26).margin_bottom(26).margin_start(26).margin_end(26).build();
        column.append(&app.picture);
        column.append(&app.title);
        column.append(&app.text);
        column.append(&grid);
        // The pane sits in the middle; its size is its content's.
        let words = gtk::Box::builder().halign(gtk::Align::Center).valign(gtk::Align::Center).width_request(560).build();
        column.set_hexpand(true);
        words.append(&column);
        let behind = gtk::Picture::builder().file(&gtk::gio::File::for_path(satchel::resource("behind.svg"))).content_fit(gtk::ContentFit::Cover).can_shrink(true).build();
        let pane = glass::Pane::new(&behind, &words);

        let me = app.clone();
        ui::events(move |e| match e {
            Event::Opened { action, files } => {
                match action.as_deref() {
                    Some("timer") => me.start_timer(),
                    Some("camera") => me.show_camera(),
                    _ => {}
                }
                if *files > 0 {
                    me.read(satchel::next_file());
                }
            }
            Event::ShortcutTaken(_) => me.say("Super + Shift + Y", "Something else already uses these keys."),
            Event::Shortcut(id) if id == "timer" => me.start_timer(),
            Event::Bar => me.say("Hello again", "You clicked the pill in the MAN Bar."),
            Event::Focus(on) => me.say("Focus", if *on { "On: this app keeps quiet." } else { "Off." }),
            _ => {}
        });
        pane
    });
}
