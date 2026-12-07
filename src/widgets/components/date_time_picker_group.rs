use std::{
    cell::{Cell, OnceCell, RefCell},
    marker::PhantomData,
};

use adw::{prelude::*, subclass::prelude::*};
use glib::{SignalHandlerId, TimeZone, clone};
use gtk::{Adjustment, EventControllerFocus, Popover, SpinButton, Widget};

use crate::utils::Date;

use super::{date_picker_row::DatePickerRow, time_zone_picker_dialog::TimeZonePickerDialog};

#[derive(Debug, PartialEq, Eq)]
enum Mode {
    DateTime,
    Date,
}

#[derive(Debug)]
enum DateTimeUpdate {
    LoadDateTime {
        date_time: glib::DateTime,
        mode: Mode,
    },
    LoadDate(Date),
    Commit,
    Timezone(TimeZone),
    Date(Option<Date>),
    Hour(i32),
    Minute(i32),
    Mode,
    Ambiguous,
}

#[derive(Debug)]
enum Resolution {
    Gap,
    Unique(glib::DateTime),
    Fold {
        earlier: glib::DateTime,
        later: glib::DateTime,
    },
}

mod imp {
    use super::*;

    #[derive(Debug, gtk::CompositeTemplate, glib::Properties)]
    #[template(file = "data/resources/ui/components/date_time_picker_group.blp")]
    #[properties(wrapper_type = super::DateTimePickerGroup)]
    pub struct DateTimePickerGroup {
        #[property(get, set)]
        date_title: RefCell<String>,
        #[property(get, set)]
        time_title: RefCell<String>,
        #[property(get, set = Self::set_date_only, explicit_notify)]
        date_only: Cell<bool>,
        #[property(get, nullable)]
        date_time: RefCell<Option<glib::DateTime>>,
        #[property(get = Self::preview_date_time, nullable)]
        preview_date_time: PhantomData<Option<glib::DateTime>>,

        #[property(get, set = Self::set_external_error, explicit_notify)]
        external_error: Cell<bool>,

        #[template_child]
        date: TemplateChild<DatePickerRow>,
        #[template_child]
        time: TemplateChild<adw::EntryRow>,
        #[template_child]
        hour: TemplateChild<Adjustment>,
        #[template_child]
        minute: TemplateChild<Adjustment>,
        #[template_child]
        popover: TemplateChild<Popover>,
        #[template_child]
        row_focus: TemplateChild<EventControllerFocus>,
        #[template_child]
        button_focus: TemplateChild<EventControllerFocus>,
        #[template_child]
        timezone_button_content: TemplateChild<adw::ButtonContent>,
        #[template_child]
        ambiguity_row: TemplateChild<adw::ActionRow>,
        #[template_child]
        ambiguous: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        gap: TemplateChild<gtk::Label>,

        timezone: RefCell<TimeZone>,
        date_handler: OnceCell<SignalHandlerId>,
        preview_date_handler: OnceCell<SignalHandlerId>,
        time_handler: OnceCell<SignalHandlerId>,
        hour_handler: OnceCell<SignalHandlerId>,
        minute_handler: OnceCell<SignalHandlerId>,
        ambiguous_handler: OnceCell<SignalHandlerId>,
    }

    impl Default for DateTimePickerGroup {
        fn default() -> Self {
            Self {
                date_title: RefCell::new(String::new()),
                time_title: RefCell::new(String::new()),
                date_only: Cell::default(),
                date_time: RefCell::default(),
                preview_date_time: PhantomData,
                external_error: Cell::default(),
                date: TemplateChild::default(),
                time: TemplateChild::default(),
                hour: TemplateChild::default(),
                minute: TemplateChild::default(),
                popover: TemplateChild::default(),
                row_focus: TemplateChild::default(),
                button_focus: TemplateChild::default(),
                timezone_button_content: TemplateChild::default(),
                ambiguity_row: TemplateChild::default(),
                ambiguous: TemplateChild::default(),
                gap: TemplateChild::default(),
                timezone: RefCell::new(TimeZone::utc()),
                date_handler: OnceCell::default(),
                preview_date_handler: OnceCell::default(),
                time_handler: OnceCell::default(),
                hour_handler: OnceCell::default(),
                minute_handler: OnceCell::default(),
                ambiguous_handler: OnceCell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DateTimePickerGroup {
        const NAME: &'static str = "DateTimePickerGroup";
        type Type = super::DateTimePickerGroup;
        type ParentType = adw::PreferencesGroup;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for DateTimePickerGroup {
        fn constructed(&self) {
            self.parent_constructed();

            let date_handler = self.date.connect_date_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |date_picker| {
                    imp.update_date_time(DateTimeUpdate::Date(date_picker.date()));
                }
            ));
            self.date_handler.set(date_handler).unwrap();

            let preview_date_handler = self.date.connect_preview_date_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_date_picker| {
                    imp.obj().notify_preview_date_time();
                }
            ));
            self.preview_date_handler.set(preview_date_handler).unwrap();

            let time_handler = self.time.connect_changed(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    imp.obj().notify_preview_date_time();
                }
            ));
            self.time_handler.set(time_handler).unwrap();

            let hour_handler = self.hour.connect_value_changed(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    let hour = imp.hour.value() as i32;
                    imp.update_date_time(DateTimeUpdate::Hour(hour));
                }
            ));
            self.hour_handler.set(hour_handler).unwrap();

            let minute_handler = self.minute.connect_value_changed(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    let minute = imp.minute.value() as i32;
                    imp.update_date_time(DateTimeUpdate::Minute(minute));
                }
            ));
            self.minute_handler.set(minute_handler).unwrap();

            let ambiguous_handler = self.ambiguous.connect_active_name_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_ambiguous| {
                    imp.update_date_time(DateTimeUpdate::Ambiguous);
                }
            ));
            self.ambiguous_handler.set(ambiguous_handler).unwrap();

            self.update_date_time(DateTimeUpdate::LoadDateTime {
                date_time: glib::DateTime::from_utc(2000, 1, 1, 0, 0, 0.0).unwrap(),
                mode: Mode::DateTime,
            });
        }
    }

    impl WidgetImpl for DateTimePickerGroup {}
    impl PreferencesGroupImpl for DateTimePickerGroup {}

    #[gtk::template_callbacks]
    impl DateTimePickerGroup {
        pub(super) fn update_date_time(&self, update: DateTimeUpdate) {
            let date_handler = self.date_handler.get().unwrap();
            let preview_date_handler = self.preview_date_handler.get().unwrap();
            let time_handler = self.time_handler.get().unwrap();
            let hour_handler = self.hour_handler.get().unwrap();
            let minute_handler = self.minute_handler.get().unwrap();
            let ambiguous_handler = self.ambiguous_handler.get().unwrap();

            let _notifications_guard = self.obj().freeze_notify();
            self.date.block_signal(date_handler);
            self.date.block_signal(preview_date_handler);
            self.time.block_signal(time_handler);
            self.hour.block_signal(hour_handler);
            self.minute.block_signal(minute_handler);
            self.ambiguous.block_signal(ambiguous_handler);

            let (date, date_only, time, timezone, ambiguous) = match update {
                DateTimeUpdate::LoadDateTime { date_time, mode } => {
                    let date = Date::from(&date_time);
                    let hour = date_time.hour();
                    let minute = date_time.minute();
                    let timezone = date_time.timezone();

                    let ambiguous = if self.date_only.get() {
                        "earlier"
                    } else {
                        match Self::resolve(date, hour, minute, &timezone) {
                            Resolution::Fold { later, .. } => {
                                if date_time.utc_offset() == later.utc_offset() {
                                    "later"
                                } else {
                                    "earlier"
                                }
                            }
                            _ => "earlier",
                        }
                    };

                    (
                        Some(date),
                        mode == Mode::Date,
                        Some((hour, minute)),
                        timezone,
                        ambiguous.to_string(),
                    )
                }
                DateTimeUpdate::LoadDate(date) => (
                    Some(date),
                    self.date_only.get(),
                    Self::parse(&self.time.text()),
                    self.timezone.borrow().clone(),
                    self.ambiguous.active_name().unwrap().to_string(),
                ),
                DateTimeUpdate::Commit => {
                    self.date.commit();
                    (
                        self.date.date(),
                        self.date_only.get(),
                        Self::parse(&self.time.text()),
                        self.timezone.borrow().clone(),
                        self.ambiguous.active_name().unwrap().to_string(),
                    )
                }
                DateTimeUpdate::Timezone(timezone) => (
                    self.date.date(),
                    self.date_only.get(),
                    Self::parse(&self.time.text()),
                    timezone,
                    self.ambiguous.active_name().unwrap().to_string(),
                ),
                DateTimeUpdate::Date(date) => (
                    date,
                    self.date_only.get(),
                    Self::parse(&self.time.text()),
                    self.timezone.borrow().clone(),
                    self.ambiguous.active_name().unwrap().to_string(),
                ),
                DateTimeUpdate::Hour(hour) => (
                    self.date.date(),
                    self.date_only.get(),
                    Some((hour, self.minute.value() as i32)),
                    self.timezone.borrow().clone(),
                    self.ambiguous.active_name().unwrap().to_string(),
                ),
                DateTimeUpdate::Minute(minute) => (
                    self.date.date(),
                    self.date_only.get(),
                    Some((self.hour.value() as i32, minute)),
                    self.timezone.borrow().clone(),
                    self.ambiguous.active_name().unwrap().to_string(),
                ),
                DateTimeUpdate::Mode => (
                    self.date.date(),
                    self.date_only.get(),
                    Self::parse(&self.time.text()),
                    self.timezone.borrow().clone(),
                    self.ambiguous.active_name().unwrap().to_string(),
                ),
                DateTimeUpdate::Ambiguous => (
                    self.date.date(),
                    self.date_only.get(),
                    Self::parse(&self.time.text()),
                    self.timezone.borrow().clone(),
                    self.ambiguous.active_name().unwrap().to_string(),
                ),
            };

            let resolution = if date_only {
                date.map(|date| Self::resolve(date, 0, 0, &TimeZone::utc()))
            } else {
                match (date, time) {
                    (Some(date), Some((hour, minute))) => {
                        Some(Self::resolve(date, hour, minute, &timezone))
                    }
                    _ => None,
                }
            };
            self.set_date_only(date_only);
            self.ambiguity_row.set_visible(
                !self.date_only.get() && matches!(&resolution, Some(Resolution::Fold { .. })),
            );
            let date_time = match resolution {
                Some(Resolution::Unique(date_time)) => {
                    self.ambiguous.set_active_name(Some("earlier"));
                    Some(date_time)
                }
                Some(Resolution::Fold { earlier, later }) => {
                    self.ambiguous.set_active_name(Some(ambiguous.as_str()));
                    Some(if ambiguous == "later" { later } else { earlier })
                }
                _ => None,
            };

            if let Some(date) = date {
                self.date.set_date(date);
            }
            if let Some((hour, minute)) = time {
                self.time.set_text(&Self::format_time(hour, minute));
                self.hour.set_value(hour as f64);
                self.minute.set_value(minute as f64);
            }
            self.timezone.replace(timezone.clone());
            self.timezone_button_content
                .set_label(&timezone.identifier());

            let previous = self.date_time.replace(date_time.clone());

            self.update_time_error_style();

            self.date.unblock_signal(date_handler);
            self.date.unblock_signal(preview_date_handler);
            self.time.unblock_signal(time_handler);
            self.hour.unblock_signal(hour_handler);
            self.minute.unblock_signal(minute_handler);
            self.ambiguous.unblock_signal(ambiguous_handler);

            let date_time_changed = match (previous, date_time) {
                (Some(previous), Some(date_time)) => {
                    previous != date_time
                        || previous.timezone().identifier() != date_time.timezone().identifier()
                }
                (None, None) => false,
                _ => true,
            };

            self.obj().notify_preview_date_time();

            if date_time_changed {
                self.obj().notify_date_time();
            }
        }

        fn set_date_only(&self, date_only: bool) {
            if self.date_only.get() == date_only {
                return;
            }

            let _notifications = self.obj().freeze_notify();
            self.date_only.set(date_only);

            self.update_date_time(DateTimeUpdate::Mode);

            self.obj().notify_date_only();
        }

        fn set_external_error(&self, error: bool) {
            if self.external_error.get() == error {
                return;
            }

            self.external_error.set(error);
            self.date.set_external_error(error);
            if error {
                self.ambiguity_row.add_css_class("error");
            } else {
                self.ambiguity_row.remove_css_class("error");
            }
            self.update_time_error_style();

            self.obj().notify_external_error();
        }

        fn preview_date_time(&self) -> Option<glib::DateTime> {
            let preview_date = self.date.preview_date()?;
            let resolution = if self.date_only.get() {
                Self::resolve(preview_date, 0, 0, &TimeZone::utc())
            } else {
                let (hour, minute) = Self::parse(&self.time.text())?;
                Self::resolve(preview_date, hour, minute, &self.timezone.borrow())
            };

            match resolution {
                Resolution::Gap => None,
                Resolution::Unique(date_time) => Some(date_time),
                Resolution::Fold { earlier, later } => {
                    if self.ambiguous.active_name().unwrap() == "later" {
                        Some(later)
                    } else {
                        Some(earlier)
                    }
                }
            }
        }

        fn update_time_error_style(&self) {
            let time_entry_focused =
                self.row_focus.contains_focus() && !self.button_focus.contains_focus();
            let time_error = Self::parse(&self.time.text()).is_none();
            let external_error = self.external_error.get();

            let would_be_gap = match (self.date.date(), Self::parse(&self.time.text())) {
                (Some(date), Some((hour, minute))) => {
                    match Self::resolve(date, hour, minute, &self.timezone.borrow()) {
                        Resolution::Gap => true,
                        _ => false,
                    }
                }
                _ => false,
            };
            let gap = !self.date_only.get() && would_be_gap;

            self.gap.set_visible(!time_entry_focused && gap);

            if !time_entry_focused && (time_error || external_error || gap) {
                self.time.add_css_class("error");
            } else {
                self.time.remove_css_class("error");
            }
        }

        #[template_callback]
        fn maybe_commit_time(&self) {
            if self.row_focus.contains_focus() && !self.button_focus.contains_focus() {
                self.update_time_error_style();
                return;
            }

            self.update_date_time(DateTimeUpdate::Commit);
        }

        #[template_callback]
        fn format_spin_time(&self, spin_button: Widget) -> bool {
            let spin_button = spin_button
                .downcast::<SpinButton>()
                .expect("Widget should be a spin button");
            let adjustment = spin_button.adjustment();
            let value = adjustment.value();
            spin_button.set_text(&format!("{value:02}"));
            true
        }

        #[template_callback]
        fn select_timezone(&self) {
            self.popover.popdown();
            let dialog = TimeZonePickerDialog::new();
            dialog.connect_time_zone_picked(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_dialog, timezone_id| {
                    let timezone = TimeZone::from_identifier(Some(&timezone_id))
                        .expect("TimeZone ID should be valid");

                    imp.update_date_time(DateTimeUpdate::Timezone(timezone));
                }
            ));
            dialog.present(Some(&*self.obj()));
        }

        fn format_time(hour: i32, minute: i32) -> String {
            format!("{hour:02}:{minute:02}")
        }

        fn parse(text: &str) -> Option<(i32, i32)> {
            let parts: Vec<_> = text
                .split(|char: char| !char.is_numeric())
                .filter(|part| !part.is_empty())
                .collect();

            match parts.len() {
                1 => {
                    let Ok(hour) = parts[0].parse::<i32>() else {
                        return None;
                    };
                    if hour < 0 || hour > 23 {
                        return None;
                    }
                    Some((hour, 0))
                }
                2 => {
                    let (Ok(hour), Ok(minute)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>())
                    else {
                        return None;
                    };
                    if hour < 0 || hour > 23 || minute < 0 || minute > 59 {
                        return None;
                    }
                    Some((hour, minute))
                }
                _ => None,
            }
        }

        fn resolve(date: Date, hour: i32, minute: i32, timezone: &TimeZone) -> Resolution {
            let wall =
                glib::DateTime::from_utc(date.year(), date.month(), date.day(), hour, minute, 0.0)
                    .unwrap();
            let wall_seconds = wall.to_unix();
            let mut candidates = Vec::with_capacity(2);
            for time_type in [glib::TimeType::Standard, glib::TimeType::Daylight] {
                let interval = timezone.find_interval(time_type, wall_seconds);
                if interval == -1 {
                    continue;
                }
                let unix_seconds = wall_seconds - timezone.offset(interval) as i64;
                let utc_time = glib::DateTime::from_unix_utc(unix_seconds).unwrap();
                let Ok(candidate) = utc_time.to_timezone(timezone) else {
                    continue;
                };

                assert_eq!(candidate.year(), date.year());
                assert_eq!(candidate.month(), date.month());
                assert_eq!(candidate.day_of_month(), date.day());
                assert_eq!(candidate.hour(), hour);
                assert_eq!(candidate.minute(), minute);
                assert_eq!(candidate.second(), 0);

                candidates.push(candidate);
            }

            candidates.sort_by_key(glib::DateTime::to_unix);
            candidates.dedup_by_key(|candidate| candidate.to_unix());

            match candidates.as_slice() {
                [] => Resolution::Gap,
                [date_time] => Resolution::Unique(date_time.clone()),
                [earlier, later] => Resolution::Fold {
                    earlier: earlier.clone(),
                    later: later.clone(),
                },
                _ => unreachable!(),
            }
        }
    }
}

glib::wrapper! {
    pub struct DateTimePickerGroup(ObjectSubclass<imp::DateTimePickerGroup>)
        @extends gtk::Widget, adw::PreferencesGroup,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl DateTimePickerGroup {
    pub fn set_date(&self, date: Date) {
        self.imp().update_date_time(DateTimeUpdate::LoadDate(date));
    }

    pub fn set_date_time(&self, date_time: glib::DateTime, date_only: bool) {
        self.imp().update_date_time(DateTimeUpdate::LoadDateTime {
            date_time,
            mode: if date_only {
                Mode::Date
            } else {
                Mode::DateTime
            },
        });
    }

    pub fn commit(&self) {
        self.imp().update_date_time(DateTimeUpdate::Commit);
    }
}
