use std::{
    cell::{Cell, Ref, RefCell},
    rc::Rc,
};

use adw::{prelude::*, subclass::prelude::*};
use gtk::{graphene, pango};

use crate::{utils::WeekDay, widgets::window::Styling};

mod days;

use days::{GridGeometry, NumberMetrics};

/// The grid's text, laid out for its current typography.
///
/// The grid owns its layouts, like a label does, instead of using a label child. Typography is
/// only known during layout, once CSS is up to date, and changing a child label then would queue
/// another resize in the middle of the allocation.
#[derive(Debug)]
struct Layouts {
    context_serial: u32,
    geometry: GridGeometry,
    /// Keeps the shared cache entry alive while this grid uses it.
    _metrics: Rc<NumberMetrics>,
    days: pango::Layout,
    /// Today's number alone, drawn in the accent color over the gap left in `days`.
    today: Option<pango::Layout>,
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct YearViewDayGrid {
        pub(super) month: Cell<Option<(i32, i32, WeekDay)>>,
        pub(super) today: Cell<Option<i32>>,
        pub(super) gap: Cell<i32>,
        /// Never visible: its style provides today's color, and changing it redraws the grid.
        pub(super) accent: RefCell<Option<adw::Bin>>,
        layouts: RefCell<Option<Layouts>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for YearViewDayGrid {
        const NAME: &'static str = "YearViewDayGrid";
        type Type = super::YearViewDayGrid;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("year-view-days");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for YearViewDayGrid {
        fn dispose(&self) {
            if let Some(accent) = self.accent.take() {
                accent.unparent();
            }
        }
    }

    impl WidgetImpl for YearViewDayGrid {
        fn unroot(&self) {
            // The widget's Pango context is dropped with its root.
            self.layouts.take();
            self.parent_unroot();
        }

        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let geometry = self.layouts().geometry;
            let size = match orientation {
                gtk::Orientation::Horizontal => geometry.width(),
                gtk::Orientation::Vertical => geometry.height(),
                _ => unreachable!(),
            };
            (size, size, -1, -1)
        }

        fn size_allocate(&self, _width: i32, _height: i32, _baseline: i32) {
            if let Some(accent) = self.accent.borrow().as_ref() {
                accent.measure(gtk::Orientation::Horizontal, -1);
                accent.measure(gtk::Orientation::Vertical, -1);
                accent.allocate(0, 0, -1, None);
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let layouts = self.layouts();
            let accent = self.accent.borrow();

            // Place the text like a start-aligned label.
            let (_, logical) = layouts.days.pixel_extents();
            let x = match obj.direction() {
                gtk::TextDirection::Rtl => obj.width() - logical.width(),
                _ => 0,
            } - logical.x();
            // Each row's fixed height adds half a gap above its numbers.
            let y = -layouts.geometry.gap() as f32 / 2.0;

            snapshot.save();
            snapshot.translate(&graphene::Point::new(x as f32, y));
            snapshot.append_layout(&layouts.days, &obj.color());
            if let (Some(today), Some(accent)) = (&layouts.today, &*accent) {
                snapshot.append_layout(today, &accent.color());
            }
            snapshot.restore();

            if let Some(accent) = &*accent {
                // It draws nothing, but GTK only forwards its later redraws once it was drawn.
                obj.snapshot_child(accent, snapshot);
            }
        }
    }

    impl YearViewDayGrid {
        /// Returns the layouts, rebuilding them if the typography or the gap changed.
        fn layouts(&self) -> Ref<'_, Layouts> {
            let obj = self.obj();
            let context = obj.pango_context();
            let is_current = self.layouts.borrow().as_ref().is_some_and(|layouts| {
                layouts.days.context() == context
                    && layouts.context_serial == context.serial()
                    && layouts.geometry.gap() == self.gap.get()
            });
            if !is_current {
                let metrics = NumberMetrics::shared(&context, &obj.settings());
                let geometry = GridGeometry::new(&metrics, self.gap.get());
                let (days, today) = self.texts();
                let layouts = Layouts {
                    context_serial: context.serial(),
                    geometry,
                    _metrics: metrics,
                    days: self.create_layout(geometry, &days),
                    today: today.map(|today| self.create_layout(geometry, &today)),
                };
                self.layouts.replace(Some(layouts));
            }
            Ref::map(self.layouts.borrow(), |layouts| layouts.as_ref().unwrap())
        }

        fn create_layout(&self, geometry: GridGeometry, text: &str) -> pango::Layout {
            let obj = self.obj();
            let layout = obj.create_pango_layout(Some(text));
            if obj.direction() == gtk::TextDirection::Rtl {
                layout.set_alignment(pango::Alignment::Right);
            }
            layout.set_tabs(Some(&geometry.tabs()));
            layout.set_attributes(Some(&geometry.attributes()));
            layout
        }

        /// Returns the month's text without today, and today's number alone.
        fn texts(&self) -> (String, Option<String>) {
            let Some((year, month, week_start)) = self.month.get() else {
                return (String::new(), None);
            };
            let today = self.today.get();
            let days = days::month_text(year, month, week_start, |day| Some(day) != today);
            let today =
                today.map(|today| days::month_text(year, month, week_start, |day| day == today));
            (days, today)
        }

        pub(super) fn update_texts(&self) {
            if let Some(layouts) = self.layouts.borrow_mut().as_mut() {
                let (days, today) = self.texts();
                layouts.days.set_text(&days);
                layouts.today = today.map(|today| self.create_layout(layouts.geometry, &today));
            }
            self.obj().queue_draw();
        }

        pub(super) fn update_accent(&self) {
            let obj = self.obj();
            let mut accent = self.accent.borrow_mut();
            match (self.today.get(), accent.as_ref()) {
                (Some(_), None) => {
                    let bin = adw::Bin::builder()
                        .css_classes(["accent"])
                        .can_target(false)
                        .accessible_role(gtk::AccessibleRole::Presentation)
                        .build();
                    bin.set_parent(&*obj);
                    *accent = Some(bin);
                }
                (None, Some(_)) => {
                    if let Some(bin) = accent.take() {
                        bin.unparent();
                    }
                }
                _ => {}
            }
        }
    }
}

glib::wrapper! {
    /// The day numbers of a month, in a fixed grid of seven columns and six rows.
    pub struct YearViewDayGrid(ObjectSubclass<imp::YearViewDayGrid>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl YearViewDayGrid {
    pub(super) fn set_month(&self, year: i32, month: i32, week_start: WeekDay) {
        let imp = self.imp();
        let value = Some((year, month, week_start));
        if imp.month.replace(value) != value {
            imp.update_texts();
        }
    }

    /// Sets the day of the month to highlight, if any.
    pub(super) fn set_today(&self, today: Option<i32>) {
        let imp = self.imp();
        if imp.today.replace(today) != today {
            imp.update_accent();
            imp.update_texts();
        }
    }

    pub(super) fn set_styling(&self, styling: Styling) {
        for class in ["narrow", "medium", "wide"] {
            self.remove_css_class(class);
        }
        let (class, gap) = match styling {
            Styling::Narrow => ("narrow", 3),
            Styling::Medium => ("medium", 12),
            Styling::Wide => ("wide", 12),
        };
        self.add_css_class(class);
        // A font change from the new class reaches the widget's Pango context, and GTK measures
        // it again. The gap is ours to report.
        if self.imp().gap.replace(gap) != gap {
            self.queue_resize();
        }
    }
}
