use std::cell::{Cell, RefCell};

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use glib::{SignalHandlerId, clone};

use crate::{Application, system::System, utils::TemplateCallbacks, widgets::window::Styling};

use super::year_view_day_grid::YearViewDayGrid;

mod imp {
    use super::*;

    #[derive(Debug, gtk::CompositeTemplate, glib::Properties)]
    #[template(file = "data/resources/ui/views/year_view/year_view_cell.blp")]
    #[properties(wrapper_type = super::YearViewCell)]
    pub struct YearViewCell {
        #[property(get, set, construct, default_value = 1)]
        year: Cell<i32>,
        #[property(get, construct_only, default_value = 1)]
        month: Cell<i32>,
        #[property(get, set, construct, builder(Styling::default()))]
        styling: Cell<Styling>,

        #[template_child]
        month_label: TemplateChild<gtk::Label>,
        #[template_child]
        day_grid: TemplateChild<YearViewDayGrid>,

        system_handlers: RefCell<Option<(System, [SignalHandlerId; 2])>>,
    }

    impl Default for YearViewCell {
        fn default() -> Self {
            Self {
                year: Cell::new(1),
                month: Cell::new(1),
                styling: Cell::default(),
                month_label: TemplateChild::default(),
                day_grid: TemplateChild::default(),
                system_handlers: RefCell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for YearViewCell {
        const NAME: &'static str = "YearViewCell";
        type Type = super::YearViewCell;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            YearViewDayGrid::ensure_type();
            klass.bind_template();
            TemplateCallbacks::bind_template_callbacks(klass);
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for YearViewCell {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.connect_year_notify(|obj| {
                let imp = obj.imp();
                imp.update_month(&Application::default().system());
                imp.update_today();
                imp.update_accessible_name();
            });
            obj.connect_styling_notify(|obj| obj.imp().update_styling());

            let system = Application::default().system();
            let datetime_handler = system.connect_datetime_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| imp.update_today()
            ));
            let first_week_day_handler = system.connect_first_week_day_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |system| imp.update_month(system)
            ));

            self.day_grid.set_accent_source(&self.month_label);
            self.update_styling();
            self.update_month(&system);
            self.update_today();
            self.system_handlers
                .replace(Some((system, [datetime_handler, first_week_day_handler])));
        }

        fn dispose(&self) {
            if let Some((system, handlers)) = self.system_handlers.take() {
                for handler in handlers {
                    system.disconnect(handler);
                }
            }
            if self.day_grid.is_bound() {
                self.dispose_template();
            }
        }
    }

    impl WidgetImpl for YearViewCell {
        fn root(&self) {
            self.parent_root();
            // GtkFlowBox has taken ownership of its focusable wrapper by this point.
            self.update_accessible_name();
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let (grid_size, ..) = self.day_grid.measure(orientation, -1);
            let (heading_minimum, heading_natural, ..) =
                self.month_label.measure(orientation, for_size);
            match orientation {
                gtk::Orientation::Horizontal => {
                    let width = heading_minimum.max(grid_size);
                    (width, width, -1, -1)
                }
                gtk::Orientation::Vertical => {
                    let grid_height = self.heading_spacing() + grid_size;
                    (
                        heading_minimum + grid_height,
                        heading_natural + grid_height,
                        -1,
                        -1,
                    )
                }
                _ => unreachable!(),
            }
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let (grid_width, ..) = self.day_grid.measure(gtk::Orientation::Horizontal, -1);
            let (grid_height, ..) = self.day_grid.measure(gtk::Orientation::Vertical, -1);
            let (heading_height, ..) = self.month_label.measure(gtk::Orientation::Vertical, width);

            // Give the heading the same width and leading edge as the grid, even when it ellipsizes.
            let x = (width - grid_width) / 2;
            self.month_label
                .size_allocate(&gtk::Allocation::new(x, 0, grid_width, heading_height), -1);
            self.day_grid.size_allocate(
                &gtk::Allocation::new(
                    x,
                    heading_height + self.heading_spacing(),
                    grid_width,
                    grid_height,
                ),
                -1,
            );
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            // A heading-only color change can leave the grid's render node cached.
            self.day_grid.check_accent();
            self.parent_snapshot(snapshot);
        }
    }

    impl YearViewCell {
        fn update_accessible_name(&self) {
            let obj = self.obj();
            if obj.root().is_none() {
                return;
            }
            let Some(item) = obj.parent().and_downcast::<gtk::FlowBoxChild>() else {
                return;
            };
            let month = TemplateCallbacks::capitalized_month_name(self.month.get());
            // TRANSLATORS: Accessible name of a month in the year view, e.g. “January 2026”.
            let name = gettext("{month} {year}")
                .replace("{month}", &month)
                .replace("{year}", &self.year.get().to_string());
            item.update_property(&[gtk::accessible::Property::Label(&name)]);
        }

        fn update_month(&self, system: &System) {
            self.day_grid
                .set_month(self.year.get(), self.month.get(), system.first_week_day());
        }

        fn update_today(&self) {
            let dt = Application::default().system().datetime();
            let is_current_month = self.year.get() == dt.year() && self.month.get() == dt.month();
            if is_current_month {
                self.month_label.add_css_class("accent");
            } else {
                self.month_label.remove_css_class("accent");
            }
            self.day_grid
                .set_today(is_current_month.then_some(dt.day_of_month() as usize));
        }

        fn heading_spacing(&self) -> i32 {
            match self.styling.get() {
                Styling::Narrow => 6,
                Styling::Medium | Styling::Wide => 12,
            }
        }

        fn update_styling(&self) {
            let styling = self.styling.get();
            self.month_label.remove_css_class("caption-heading");
            self.month_label.remove_css_class("title-4");
            self.month_label.add_css_class(match styling {
                Styling::Narrow => "caption-heading",
                Styling::Medium | Styling::Wide => "title-4",
            });
            self.day_grid.set_styling(styling);
        }
    }
}

glib::wrapper! {
    pub struct YearViewCell(ObjectSubclass<imp::YearViewCell>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl YearViewCell {
    pub fn new(year: i32, month: i32) -> Self {
        glib::Object::builder()
            .property("year", year)
            .property("month", month)
            .build()
    }
}
