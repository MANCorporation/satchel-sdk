//! Exact places that still follow the window: each thing holds on to the left, the
//! right, the middle, or both sides (then it stretches).
use gtk::glib::{self, Properties};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::Cell;

mod imp {
    use super::*;

    #[derive(Properties)]
    #[properties(wrapper_type = super::Canvas)]
    pub struct Canvas {
        /// The size it was drawn at.
        #[property(get, set = Self::set_width, minimum = 1, maximum = 10000, default = 480)]
        design_width: Cell<i32>,
        #[property(get, set = Self::set_height, minimum = 1, maximum = 10000, default = 360)]
        design_height: Cell<i32>,
    }
    impl Default for Canvas {
        fn default() -> Self {
            Self { design_width: Cell::new(480), design_height: Cell::new(360) }
        }
    }
    impl Canvas {
        fn set_width(&self, v: i32) {
            self.design_width.set(v);
            self.obj().queue_resize();
        }
        fn set_height(&self, v: i32) {
            self.design_height.set(v);
            self.obj().queue_resize();
        }
    }
    #[glib::object_subclass]
    impl ObjectSubclass for Canvas {
        const NAME: &'static str = "SatchelCanvas";
        type Type = super::Canvas;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::Buildable,);
        fn class_init(c: &mut Self::Class) {
            c.set_layout_manager_type::<super::CanvasLayout>();
            c.set_css_name("canvas");
        }
    }
    #[glib::derived_properties]
    impl ObjectImpl for Canvas {
        fn dispose(&self) {
            while let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }
    impl WidgetImpl for Canvas {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let me = self.obj();
            let all: Vec<gtk::Widget> = std::iter::successors(me.first_child(), |c| c.next_sibling()).collect();
            for (i, c) in all.iter().enumerate() {
                if c.has_css_class("glass-frost") && c.is_mapped() {
                    if let Some(area) = c.compute_bounds(&*me) {
                        let below = gtk::Snapshot::new();
                        all[..i].iter().for_each(|b| me.snapshot_child(b, &below));
                        let below = below.to_node();
                        super::super::glass::draw(s, area, 24., 22., |s| {
                            if let Some(n) = &below {
                                s.append_node(n);
                            }
                        });
                    }
                }
                me.snapshot_child(c, s);
            }
        }
    }
    impl BuildableImpl for Canvas {}

    #[derive(Default)]
    pub struct CanvasLayout;
    #[glib::object_subclass]
    impl ObjectSubclass for CanvasLayout {
        const NAME: &'static str = "SatchelCanvasLayout";
        type Type = super::CanvasLayout;
        type ParentType = gtk::LayoutManager;
    }
    impl ObjectImpl for CanvasLayout {}

    fn children(w: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> {
        std::iter::successors(w.first_child(), |c| c.next_sibling()).filter(|c| c.should_layout())
    }

    impl LayoutManagerImpl for CanvasLayout {
        fn layout_child_type() -> Option<glib::Type> {
            Some(super::CanvasChild::static_type())
        }
        fn request_mode(&self, _: &gtk::Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }
        fn measure(&self, w: &gtk::Widget, o: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            let c = w.downcast_ref::<super::Canvas>().expect("canvas");
            let across = o == gtk::Orientation::Horizontal;
            let full = if across { c.design_width() } else { c.design_height() };
            // It can get smaller only as far as everything that stretches can.
            let mut slack: Option<i32> = None;
            for child in children(w) {
                let p = self.obj().child(&child);
                let (anchor, len) = if across { (p.anchor_h(), p.width()) } else { (p.anchor_v(), p.height()) };
                let min = child.measure(o, -1).0;
                if anchor == 2 {
                    let s = (len - min).max(0);
                    slack = Some(slack.map_or(s, |x| x.min(s)));
                }
            }
            (full - slack.unwrap_or(0), full, -1, -1)
        }
        fn allocate(&self, w: &gtk::Widget, width: i32, height: i32, _: i32) {
            let c = w.downcast_ref::<super::Canvas>().expect("canvas");
            for child in children(w) {
                let p = self.obj().child(&child);
                let (x, cw) = super::place(p.anchor_h(), p.x(), p.width(), width - c.design_width());
                let (y, ch) = super::place(p.anchor_v(), p.y(), p.height(), height - c.design_height());
                let cw = cw.max(child.measure(gtk::Orientation::Horizontal, -1).0);
                let ch = ch.max(child.measure(gtk::Orientation::Vertical, cw).0);
                child.size_allocate(&gtk::Allocation::new(x, y, cw, ch), -1);
            }
        }
    }

}

mod imp_child {
    use super::*;

    #[derive(Properties)]
    #[properties(wrapper_type = super::CanvasChild)]
    pub struct CanvasChild {
        #[property(get, set = Self::set_x)]
        x: Cell<i32>,
        #[property(get, set = Self::set_y)]
        y: Cell<i32>,
        #[property(get, set = Self::set_width, default = 120)]
        width: Cell<i32>,
        #[property(get, set = Self::set_height, default = 40)]
        height: Cell<i32>,
        /// 0 left, 1 right, 2 both (stretches), 3 middle.
        #[property(get, set = Self::set_anchor_h, minimum = 0, maximum = 3, default = 0)]
        anchor_h: Cell<i32>,
        /// 0 top, 1 bottom, 2 both (stretches), 3 middle.
        #[property(get, set = Self::set_anchor_v, minimum = 0, maximum = 3, default = 0)]
        anchor_v: Cell<i32>,
    }
    impl Default for CanvasChild {
        fn default() -> Self {
            let c = Cell::new;
            Self { x: c(0), y: c(0), width: c(120), height: c(40), anchor_h: c(0), anchor_v: c(0) }
        }
    }
    macro_rules! setters {
        ($($set:ident $field:ident),*) => { impl CanvasChild { $(fn $set(&self, v: i32) {
            if self.$field.replace(v) != v {
                self.obj().layout_manager().layout_changed();
            }
        })* } };
    }
    setters!(set_x x, set_y y, set_width width, set_height height, set_anchor_h anchor_h, set_anchor_v anchor_v);
    #[glib::object_subclass]
    impl ObjectSubclass for CanvasChild {
        const NAME: &'static str = "SatchelCanvasChild";
        type Type = super::CanvasChild;
        type ParentType = gtk::LayoutChild;
    }
    #[glib::derived_properties]
    impl ObjectImpl for CanvasChild {}
    impl LayoutChildImpl for CanvasChild {}
}

/// Where a side starts and how long it is when the window is `more` wider than drawn.
fn place(anchor: i32, at: i32, len: i32, more: i32) -> (i32, i32) {
    match anchor {
        1 => (at + more, len),
        2 => (at, (len + more).max(1)),
        3 => (at + more / 2, len),
        _ => (at, len),
    }
}

glib::wrapper! {
    /// A place for widgets at exact positions.
    pub struct Canvas(ObjectSubclass<imp::Canvas>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}
glib::wrapper! {
    pub struct CanvasLayout(ObjectSubclass<imp::CanvasLayout>) @extends gtk::LayoutManager;
}
glib::wrapper! {
    /// The place of one widget on a [`Canvas`].
    pub struct CanvasChild(ObjectSubclass<imp_child::CanvasChild>) @extends gtk::LayoutChild;
}

impl CanvasLayout {
    fn child(&self, w: &gtk::Widget) -> CanvasChild {
        self.layout_child(w).downcast().expect("canvas child")
    }
}

impl Canvas {
    pub fn new(design_width: i32, design_height: i32) -> Self {
        glib::Object::builder().property("design-width", design_width).property("design-height", design_height).build()
    }
    pub fn put(&self, w: &impl IsA<gtk::Widget>, (x, y, width, height): (i32, i32, i32, i32)) -> CanvasChild {
        w.set_parent(self);
        let p = self.place_of(w);
        p.set_properties(&[("x", &x), ("y", &y), ("width", &width), ("height", &height)]);
        p
    }
    pub fn place_of(&self, w: &impl IsA<gtk::Widget>) -> CanvasChild {
        self.layout_manager().and_downcast::<CanvasLayout>().expect("layout").child(w.as_ref())
    }
}
