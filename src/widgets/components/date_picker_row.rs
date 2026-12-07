use std::cell::{Cell, OnceCell};

use adw::{prelude::*, subclass::prelude::*};
use glib::{SignalHandlerId, clone};
use gtk::EventControllerFocus;

use crate::utils::Date;

enum DateUpdate {
    Load(Date),
    Commit,
    Calendar(Date),
}

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(file = "data/resources/ui/components/date_picker_row.blp")]
    #[properties(wrapper_type = super::DatePickerRow)]
    pub struct DatePickerRow {
        #[property(get, nullable)]
        date: Cell<Option<Date>>,
        #[property(get, nullable)]
        preview_date: Cell<Option<Date>>,
        #[property(get, set = Self::set_external_error, explicit_notify)]
        external_error: Cell<bool>,

        #[template_child]
        calendar: TemplateChild<gtk::Calendar>,
        #[template_child]
        row_focus: TemplateChild<EventControllerFocus>,
        #[template_child]
        button_focus: TemplateChild<EventControllerFocus>,

        calendar_handler: OnceCell<SignalHandlerId>,
        text_changed_handler: OnceCell<SignalHandlerId>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DatePickerRow {
        const NAME: &'static str = "DatePickerRow";
        type Type = super::DatePickerRow;
        type ParentType = adw::EntryRow;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for DatePickerRow {
        fn constructed(&self) {
            self.parent_constructed();

            let calendar_handler = self.calendar.connect_date_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    let date = Date::from(&imp.calendar.date());

                    imp.update_date(DateUpdate::Calendar(date));
                }
            ));
            self.calendar_handler.set(calendar_handler).unwrap();

            let text_changed_handler = self.obj().connect_changed(|obj| {
                let imp = obj.imp();

                let preview_date = Self::parse(&obj.text());
                if imp.preview_date.replace(preview_date) != preview_date {
                    obj.notify_preview_date();
                }
            });
            self.text_changed_handler.set(text_changed_handler).unwrap();

            self.update_date(DateUpdate::Load(Date::default()));
        }
    }

    impl WidgetImpl for DatePickerRow {}
    impl ListBoxRowImpl for DatePickerRow {}
    impl PreferencesRowImpl for DatePickerRow {}
    impl EntryRowImpl for DatePickerRow {}

    #[gtk::template_callbacks]
    impl DatePickerRow {
        pub(super) fn update_date(&self, update: DateUpdate) {
            let obj = self.obj();
            let calendar_handler = self.calendar_handler.get().unwrap();
            let text_changed_handler = self.text_changed_handler.get().unwrap();

            let date = match update {
                DateUpdate::Load(date) => Some(date),
                DateUpdate::Commit => self.preview_date.get(),
                DateUpdate::Calendar(date) => Some(date),
            };

            if let Some(date) = date {
                obj.block_signal(text_changed_handler);
                obj.set_text(&Self::format_date(date));
                obj.unblock_signal(text_changed_handler);

                self.calendar.block_signal(calendar_handler);
                self.calendar.set_date(&date.to_glib_date_time_utc());
                self.calendar.unblock_signal(calendar_handler);
            }

            let date_changed = self.date.replace(date) != date;
            let preview_changed = self.preview_date.replace(date) != date;

            self.update_error_style();

            if date_changed {
                obj.notify_date();
            }
            if preview_changed {
                obj.notify_preview_date();
            }
        }

        fn set_external_error(&self, valid: bool) {
            if self.external_error.get() == valid {
                return;
            }

            self.external_error.set(valid);
            self.update_error_style();
            self.obj().notify_external_error();
        }

        fn update_error_style(&self) {
            let entry_focused =
                self.row_focus.contains_focus() && !self.button_focus.contains_focus();
            let internal_error = self.date.get().is_none();
            let external_error = self.external_error.get();

            if !entry_focused && (internal_error || external_error) {
                self.obj().add_css_class("error");
            } else {
                self.obj().remove_css_class("error");
            }
        }

        #[template_callback]
        fn maybe_commit_date(&self) {
            if self.row_focus.contains_focus() && !self.button_focus.contains_focus() {
                self.update_error_style();
                return;
            }

            self.update_date(DateUpdate::Commit);
        }

        fn format_date(date: Date) -> String {
            date.format("%Y-%m-%d").unwrap()
        }

        fn parse(text: &str) -> Option<Date> {
            let parts: Vec<_> = text.split('-').collect();
            if parts.len() != 3 {
                return None;
            }

            let (Ok(year), Ok(month), Ok(day)) = (
                parts[0].parse::<i32>(),
                parts[1].parse::<i32>(),
                parts[2].parse::<i32>(),
            ) else {
                return None;
            };

            let Ok(date) = glib::DateTime::from_utc(year, month, day, 0, 0, 0.) else {
                return None;
            };

            Some(Date::from(&date))
        }
    }
}

glib::wrapper! {
    pub struct DatePickerRow(ObjectSubclass<imp::DatePickerRow>)
        @extends gtk::Widget, gtk::ListBoxRow, adw::PreferencesRow, adw::EntryRow,
        @implements gtk::Accessible, gtk::Actionable, gtk::Buildable, gtk::ConstraintTarget,
            gtk::Editable;
}

impl DatePickerRow {
    pub fn set_date(&self, date: Date) {
        self.imp().update_date(DateUpdate::Load(date));
    }

    pub fn commit(&self) {
        self.imp().update_date(DateUpdate::Commit);
    }
}
