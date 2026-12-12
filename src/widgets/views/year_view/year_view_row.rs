use std::{
    cell::{Cell, OnceCell},
    cmp,
};

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use glib::clone;

use crate::{Application, utils::TemplateCallbacks, widgets::window::Styling};

use super::YearViewCell;

const SIDE_MARGIN: i32 = 12;
const SPACING: i32 = 6;

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(file = "data/resources/ui/views/year_view/year_view_row.blp")]
    #[properties(wrapper_type = super::YearViewRow)]
    pub struct YearViewRow {
        #[property(get, set = Self::set_year, construct, explicit_notify)]
        year: Cell<i32>,
        #[property(get, set = Self::set_styling, construct, builder(Styling::default()))]
        styling: Cell<Styling>,

        #[template_child]
        year_label: TemplateChild<gtk::Label>,
        #[template_child]
        separator: TemplateChild<gtk::Separator>,
        #[template_child]
        month_flow_box: TemplateChild<gtk::FlowBox>,

        months: OnceCell<[gtk::FlowBoxChild; 12]>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for YearViewRow {
        const NAME: &'static str = "YearViewRow";
        type Type = super::YearViewRow;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for YearViewRow {
        fn constructed(&self) {
            self.parent_constructed();

            let obj = self.obj();

            let year = self.year.get();
            let months = std::array::from_fn(|index| {
                let cell = YearViewCell::new(year, index as i32 + 1);
                obj.bind_property("styling", &cell, "styling")
                    .sync_create()
                    .build();
                // The cell is constructed with the current year.
                obj.bind_property("year", &cell, "year").build();
                let child = gtk::FlowBoxChild::builder().child(&cell).build();
                self.month_flow_box.append(&child);
                child
            });
            self.months.set(months).unwrap();
            self.update_month_labels();

            self.update_styling();

            let application = Application::default();
            let current_year = application.system().datetime().year();
            self.update_year_label_color(current_year);

            application.system().connect_datetime_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |system| {
                    let current_year = system.datetime().year();
                    imp.update_year_label_color(current_year);
                }
            ));
        }

        fn dispose(&self) {
            self.year_label.unparent();
            self.separator.unparent();
            self.month_flow_box.unparent();
        }
    }

    impl WidgetImpl for YearViewRow {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            match orientation {
                gtk::Orientation::Horizontal => {
                    let (year_label_minimum_width, year_label_natural_width, ..) = self
                        .year_label
                        .measure(gtk::Orientation::Horizontal, for_size);
                    let (separator_minimum_width, separator_natural_width, ..) = self
                        .separator
                        .measure(gtk::Orientation::Horizontal, for_size);
                    let (month_flow_box_minimum_width, month_flow_box_natural_width, ..) = self
                        .month_flow_box
                        .measure(gtk::Orientation::Horizontal, for_size);

                    let minimum_width = cmp::max(
                        year_label_minimum_width,
                        cmp::max(separator_minimum_width, month_flow_box_minimum_width),
                    ) + SIDE_MARGIN * 2;
                    let natural_width = cmp::max(
                        year_label_natural_width,
                        cmp::max(separator_natural_width, month_flow_box_natural_width),
                    ) + SIDE_MARGIN * 2;

                    (minimum_width, natural_width, -1, -1)
                }
                gtk::Orientation::Vertical => {
                    let for_size = if for_size >= 0 {
                        for_size - SIDE_MARGIN * 2
                    } else {
                        -1
                    };
                    let (year_label_minimum_height, year_label_natural_height, ..) = self
                        .year_label
                        .measure(gtk::Orientation::Vertical, for_size);
                    let (separator_minimum_height, separator_natural_height, ..) =
                        self.separator.measure(gtk::Orientation::Vertical, for_size);
                    let (month_flow_box_minimum_height, month_flow_box_natural_height, ..) = self
                        .month_flow_box
                        .measure(gtk::Orientation::Vertical, for_size);

                    let minimum_height = year_label_minimum_height
                        + SPACING
                        + separator_minimum_height
                        + SPACING
                        + month_flow_box_minimum_height;
                    let natural_height = year_label_natural_height
                        + SPACING
                        + separator_natural_height
                        + SPACING
                        + month_flow_box_natural_height;

                    (minimum_height, natural_height, -1, -1)
                }
                _ => unreachable!(),
            }
        }

        fn size_allocate(&self, width: i32, _height: i32, baseline: i32) {
            let width = width - SIDE_MARGIN * 2;

            let (year_label_height, ..) =
                self.year_label.measure(gtk::Orientation::Vertical, width);
            let (separator_height, ..) = self.separator.measure(gtk::Orientation::Vertical, width);

            let (month_flow_box_height, ..) = self
                .month_flow_box
                .measure(gtk::Orientation::Vertical, width);

            let x_start = SIDE_MARGIN;

            let y_separator_start = year_label_height + SPACING;
            let y_grid_start = y_separator_start + separator_height + SPACING;

            self.year_label.size_allocate(
                &gtk::Allocation::new(x_start, 0, width, year_label_height),
                baseline,
            );
            self.separator.size_allocate(
                &gtk::Allocation::new(x_start, y_separator_start, width, separator_height),
                baseline,
            );
            self.month_flow_box.size_allocate(
                &gtk::Allocation::new(x_start, y_grid_start, width, month_flow_box_height),
                baseline,
            );
        }
    }

    #[gtk::template_callbacks]
    impl YearViewRow {
        fn set_year(&self, year: i32) {
            if year == self.year.get() {
                return;
            }

            self.year.set(year);

            let application = Application::default();
            let current_year = application.system().datetime().year();
            self.update_year_label_color(current_year);
            self.update_month_labels();

            self.obj().notify_year();
        }

        fn set_styling(&self, styling: Styling) {
            if styling == self.styling.get() {
                return;
            }

            self.styling.set(styling);

            self.update_styling();

            self.obj().notify_styling();
        }

        fn update_styling(&self) {
            self.year_label.remove_css_class("title-3");
            self.year_label.remove_css_class("title-1");

            match self.styling.get() {
                Styling::Narrow => {
                    self.year_label.add_css_class("title-3");
                    self.month_flow_box.set_column_spacing(6);
                    self.month_flow_box.set_row_spacing(6);
                    self.month_flow_box.set_max_children_per_line(2);
                }
                Styling::Medium => {
                    self.year_label.add_css_class("title-1");
                    self.month_flow_box.set_column_spacing(12);
                    self.month_flow_box.set_row_spacing(12);
                    self.month_flow_box.set_max_children_per_line(3);
                }
                Styling::Wide => {
                    self.year_label.add_css_class("title-1");
                    self.month_flow_box.set_column_spacing(12);
                    self.month_flow_box.set_row_spacing(12);
                    self.month_flow_box.set_max_children_per_line(4);
                }
            }
        }

        fn update_year_label_color(&self, current_year: i32) {
            if self.year.get() == current_year {
                self.year_label.add_css_class("accent");
            } else {
                self.year_label.remove_css_class("accent");
            }
        }

        /// Names each month for assistive technologies, which skip its day numbers.
        fn update_month_labels(&self) {
            // Called during construction, before the months exist.
            let Some(months) = self.months.get() else {
                return;
            };
            let year = self.year.get().to_string();
            // TRANSLATORS: Accessible name of a month in the year view, e.g. “January 2026”.
            let format = gettext("{month} {year}");
            for (month, child) in (1..).zip(months) {
                let label = format
                    .replace("{month}", &TemplateCallbacks::capitalized_month_name(month))
                    .replace("{year}", &year);
                child.update_property(&[gtk::accessible::Property::Label(&label)]);
            }
        }

        #[template_callback]
        fn get_year_label_narrow(&self) -> String {
            self.obj().year().to_string()
        }

        #[template_callback]
        fn month_cell_clicked(&self, child: gtk::FlowBoxChild) {
            let month = child.index() + 1;
            let _ = self.obj().activate_action(
                "win.push-month-view",
                Some(&(self.year.get(), month, 1).to_variant()),
            );
        }
    }
}

glib::wrapper! {
    pub struct YearViewRow(ObjectSubclass<imp::YearViewRow>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl YearViewRow {
    pub fn new(year: i32) -> Self {
        glib::Object::builder().property("year", year).build()
    }
}
