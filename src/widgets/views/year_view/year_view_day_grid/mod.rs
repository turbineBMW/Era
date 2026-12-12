use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

use adw::{prelude::*, subclass::prelude::*};

use crate::{utils::WeekDay, widgets::window::Styling};

mod context;
mod days;
use days::{DayAttributes, GridGeometry, MonthText, NumberMetrics, StyleStamp};

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(file = "data/resources/ui/views/year_view/year_view_day_grid.blp")]
    pub struct YearViewDayGrid {
        #[template_child]
        pub(super) days_label: TemplateChild<gtk::Label>,

        pub(super) day_gap: Cell<i32>,
        pub(super) day_ranges: RefCell<Vec<Range<u32>>>,
        pub(super) today: Cell<Option<usize>>,
        pub(super) accent_source: glib::WeakRef<gtk::Label>,
        geometry: Cell<Option<GridGeometry>>,
        applied_attributes: RefCell<Option<DayAttributes>>,
        accent_update: RefCell<Option<gtk::TickCallbackId>>,
        metrics: RefCell<Option<Rc<NumberMetrics>>>,
        style_stamp: RefCell<Option<StyleStamp>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for YearViewDayGrid {
        const NAME: &'static str = "YearViewDayGrid";
        type Type = super::YearViewDayGrid;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for YearViewDayGrid {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj()
                .connect_scale_factor_notify(|obj| obj.imp().invalidate_style());
        }

        fn dispose(&self) {
            self.clear_style();
            if self.days_label.is_bound() {
                self.dispose_template();
            }
        }
    }

    impl WidgetImpl for YearViewDayGrid {
        fn root(&self) {
            self.parent_root();
            self.invalidate_style();
        }

        fn unroot(&self) {
            self.clear_style();
            self.parent_unroot();
        }

        fn direction_changed(&self, previous_direction: gtk::TextDirection) {
            self.parent_direction_changed(previous_direction);
            self.invalidate_style();
        }

        fn system_setting_changed(&self, settings: &gtk::SystemSetting) {
            self.parent_system_setting_changed(settings);
            self.invalidate_style();
        }

        fn state_flags_changed(&self, flags: &gtk::StateFlags) {
            self.parent_state_flags_changed(flags);
            self.invalidate_style();
        }

        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let geometry = self.sync_layout();
            // Prepare the native label's size request after applying its tabs and attributes.
            self.days_label.measure(orientation, -1);
            let size = match orientation {
                gtk::Orientation::Horizontal => geometry.width(),
                gtk::Orientation::Vertical => geometry.height(),
                _ => unreachable!(),
            };
            (size, size, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            // Fixed line height adds half a gap at both edges. Preserve the fractional offset
            // (1.5 px in narrow mode) while only reserving the five gaps between the six rows.
            let gap = self.day_gap.get();
            let transform = gtk::gsk::Transform::new()
                .translate(&gtk::graphene::Point::new(0.0, -(gap as f32) / 2.0));
            self.days_label
                .allocate(width, height + gap, -1, Some(transform));
        }
    }

    impl YearViewDayGrid {
        pub(super) fn invalidate_style(&self) {
            self.style_stamp.take();
            self.obj().queue_resize();
            self.obj().queue_draw();
        }

        fn clear_style(&self) {
            if let Some(update) = self.accent_update.take() {
                update.remove();
            }
            self.style_stamp.take();
            self.geometry.take();
            self.metrics.take();
        }

        fn accent(&self) -> Option<gdk::RGBA> {
            self.today.get()?;
            Some(self.accent_source.upgrade()?.color())
        }

        pub(super) fn check_accent(&self) {
            if self.today.get().is_none() || self.accent_update.borrow().is_some() {
                return;
            }
            let applied_accent = self
                .applied_attributes
                .borrow()
                .as_ref()
                .and_then(DayAttributes::accent);
            if applied_accent == self.accent() {
                return;
            }
            // A color-only change can skip measurement. Keep painting the current attributes
            // until the next update, when replacing them can safely request layout.
            let update = self.obj().add_tick_callback(|obj, _| {
                let imp = obj.imp();
                imp.accent_update.take();
                if let Some(geometry) = imp.geometry.get() {
                    imp.sync_day_attributes(geometry);
                }
                glib::ControlFlow::Break
            });
            self.accent_update.replace(Some(update));
        }

        fn sync_layout(&self) -> GridGeometry {
            let stamp = StyleStamp::new(&self.days_label);
            let previous = self.geometry.get();
            let mut tabs_changed = false;
            let geometry = match previous {
                Some(geometry) if self.style_stamp.borrow().as_ref() == Some(&stamp) => geometry,
                _ => {
                    let metrics = NumberMetrics::shared(&self.days_label);
                    let geometry = GridGeometry::new(&metrics, self.day_gap.get());
                    self.metrics.replace(Some(metrics));
                    self.geometry.set(Some(geometry));
                    if previous.map(GridGeometry::tab_geometry) != Some(geometry.tab_geometry()) {
                        self.days_label.set_tabs(Some(&geometry.tabs()));
                        tabs_changed = true;
                    }
                    geometry
                }
            };
            let attributes_changed = self.sync_day_attributes(geometry);

            // Tabs and attributes can change the layout serial themselves.
            let stamp = if tabs_changed || attributes_changed {
                StyleStamp::new(&self.days_label)
            } else {
                stamp
            };
            self.style_stamp.replace(Some(stamp));
            geometry
        }

        fn sync_day_attributes(&self, geometry: GridGeometry) -> bool {
            let highlight = self
                .today
                .get()
                .zip(self.accent())
                .and_then(|(day, color)| {
                    let range = self.day_ranges.borrow().get(day - 1)?.clone();
                    Some((range, color))
                });
            let attributes = DayAttributes {
                row_pitch: geometry.row_pitch(),
                highlight,
            };
            if self.applied_attributes.borrow().as_ref() == Some(&attributes) {
                return false;
            }
            self.days_label.set_attributes(Some(&attributes.to_pango()));
            self.applied_attributes.replace(Some(attributes));
            true
        }
    }
}

glib::wrapper! {
    pub struct YearViewDayGrid(ObjectSubclass<imp::YearViewDayGrid>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl YearViewDayGrid {
    pub(super) fn set_accent_source(&self, heading: &gtk::Label) {
        self.imp().accent_source.set(Some(heading));
    }

    pub(super) fn set_month(&self, year: i32, month: i32, week_start: WeekDay) {
        let imp = self.imp();
        let text = MonthText::new(year, month, week_start);
        imp.days_label.set_label(&text.text);
        imp.day_ranges.replace(text.days);
        self.queue_resize();
        self.queue_draw();
    }

    pub(super) fn set_today(&self, today: Option<usize>) {
        let imp = self.imp();
        if imp.today.replace(today) != today {
            self.queue_resize();
            self.queue_draw();
        }
    }

    pub(super) fn set_styling(&self, styling: Styling) {
        let imp = self.imp();
        for class in ["narrow", "medium", "wide"] {
            imp.days_label.remove_css_class(class);
        }
        let (class, gap) = match styling {
            Styling::Narrow => ("narrow", 3),
            Styling::Medium => ("medium", 12),
            Styling::Wide => ("wide", 12),
        };
        imp.days_label.add_css_class(class);
        imp.day_gap.set(gap);
        imp.invalidate_style();
    }

    pub(super) fn check_accent(&self) {
        self.imp().check_accent();
    }
}
