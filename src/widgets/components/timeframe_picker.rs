use std::{
    cell::{OnceCell, RefCell},
    marker::PhantomData,
};

use adw::{prelude::*, subclass::prelude::*};
use clepsydre::Timeframe;
use glib::{SignalHandlerId, clone};

use crate::{
    utils::{Date, TemplateCallbacks},
    widgets::components::DateTimePickerGroup,
};

#[derive(Debug)]
enum TimeframeUpdate {
    Load {
        all_day: bool,
        start: glib::DateTime,
        end: glib::DateTime,
    },
    Mode,
    Commit,
    Start,
    End,
}

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(file = "data/resources/ui/components/timeframe_picker.blp")]
    #[properties(wrapper_type = super::TimeframePicker)]
    pub struct TimeframePicker {
        #[property(get, nullable)]
        timeframe: RefCell<Option<Timeframe>>,
        #[property(get = Self::preview_timeframe, nullable)]
        preview_timeframe: PhantomData<Option<Timeframe>>,

        #[template_child]
        schedule_type: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        start: TemplateChild<DateTimePickerGroup>,
        #[template_child]
        end: TemplateChild<DateTimePickerGroup>,

        schedule_type_handler: OnceCell<SignalHandlerId>,
        start_handler: OnceCell<SignalHandlerId>,
        preview_start_handler: OnceCell<SignalHandlerId>,
        end_handler: OnceCell<SignalHandlerId>,
        preview_end_handler: OnceCell<SignalHandlerId>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TimeframePicker {
        const NAME: &'static str = "TimeframePicker";
        type Type = super::TimeframePicker;
        type ParentType = adw::PreferencesGroup;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
            TemplateCallbacks::bind_template_callbacks(klass);
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for TimeframePicker {
        fn constructed(&self) {
            self.parent_constructed();

            let schedule_type_handler = self.schedule_type.connect_active_name_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    imp.update_timeframe(TimeframeUpdate::Mode);
                }
            ));
            self.schedule_type_handler
                .set(schedule_type_handler)
                .unwrap();

            let start_handler = self.start.connect_date_time_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    imp.update_timeframe(TimeframeUpdate::Start);
                }
            ));
            self.start_handler.set(start_handler).unwrap();

            let preview_start_handler = self.start.connect_preview_date_time_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    imp.obj().notify_preview_timeframe();
                }
            ));
            self.preview_start_handler
                .set(preview_start_handler)
                .unwrap();

            let end_handler = self.end.connect_date_time_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    imp.update_timeframe(TimeframeUpdate::End);
                }
            ));
            self.end_handler.set(end_handler).unwrap();

            let preview_end_handler = self.end.connect_preview_date_time_notify(clone!(
                #[weak(rename_to = imp)]
                self,
                move |_| {
                    imp.obj().notify_preview_timeframe();
                }
            ));
            self.preview_end_handler.set(preview_end_handler).unwrap();

            self.update_timeframe(TimeframeUpdate::Load {
                all_day: true,
                start: glib::DateTime::from_utc(2000, 1, 1, 0, 0, 0.0).unwrap(),
                end: glib::DateTime::from_utc(2000, 1, 2, 0, 0, 0.0).unwrap(),
            });
        }
    }

    impl WidgetImpl for TimeframePicker {}
    impl PreferencesGroupImpl for TimeframePicker {}

    #[gtk::template_callbacks]
    impl TimeframePicker {
        pub(super) fn update_timeframe(&self, update: TimeframeUpdate) {
            let schedule_type_handler = self.schedule_type_handler.get().unwrap();
            let start_handler = self.start_handler.get().unwrap();
            let preview_start_handler = self.preview_start_handler.get().unwrap();
            let end_handler = self.end_handler.get().unwrap();
            let preview_end_handler = self.preview_end_handler.get().unwrap();

            let _notifications_guard = self.obj().freeze_notify();
            self.schedule_type.block_signal(schedule_type_handler);
            self.start.block_signal(start_handler);
            self.start.block_signal(preview_start_handler);
            self.end.block_signal(end_handler);
            self.end.block_signal(preview_end_handler);

            match update {
                TimeframeUpdate::Load {
                    all_day,
                    start,
                    end,
                } => {
                    self.schedule_type.set_active_name(Some(if all_day {
                        "all-day"
                    } else {
                        "time-slot"
                    }));
                    self.start.set_date_only(all_day);
                    self.end.set_date_only(all_day);
                    self.start.set_date_time(start, all_day);
                    self.end.set_date_time(end, all_day);
                }
                TimeframeUpdate::Mode => {
                    self.start.commit();
                    self.end.commit();
                    let all_day = self.schedule_type.active_name().unwrap() == "all-day";
                    self.start.set_date_only(all_day);
                    self.end.set_date_only(all_day);
                }
                TimeframeUpdate::Commit => {
                    self.start.commit();
                    self.end.commit();
                }
                TimeframeUpdate::Start => {
                    if let (Some(start), Some(timeframe)) =
                        (self.start.date_time(), self.timeframe.borrow().clone())
                    {
                        let all_day = self.schedule_type.active_name().unwrap() == "all-day";
                        if all_day {
                            let duration = timeframe.end().difference(&timeframe.start());
                            let end = start.add_days((duration.as_days() - 1) as i32).unwrap();
                            self.end.set_date(Date::from(&end));
                        } else {
                            let end = timeframe
                                .end()
                                .add(start.difference(&timeframe.start()))
                                .unwrap();
                            self.end.set_date_time(end, all_day);
                        }
                    }
                }
                TimeframeUpdate::End => {}
            }

            let start = self.start.date_time();
            let end = self.end.date_time();
            let all_day = self.schedule_type.active_name().unwrap() == "all-day";
            let invalid_order = start > end;
            self.end.set_external_error(invalid_order);
            self.timeframe
                .replace(Self::make_timeframe(all_day, start, end));

            self.schedule_type.unblock_signal(schedule_type_handler);
            self.start.unblock_signal(start_handler);
            self.start.unblock_signal(preview_start_handler);
            self.end.unblock_signal(end_handler);
            self.end.unblock_signal(preview_end_handler);

            self.obj().notify_timeframe();
            self.obj().notify_preview_timeframe();
        }

        fn preview_timeframe(&self) -> Option<Timeframe> {
            let all_day = self.schedule_type.active_name().unwrap() == "all-day";
            let start = self.start.preview_date_time();
            let end = self.end.preview_date_time();

            Self::make_timeframe(all_day, start, end)
        }

        fn make_timeframe(
            all_day: bool,
            start: Option<glib::DateTime>,
            end: Option<glib::DateTime>,
        ) -> Option<Timeframe> {
            let start = start?;
            let end = end?;

            let end = if all_day {
                end.add_days(1).unwrap()
            } else {
                end
            };
            Timeframe::new(all_day, &start, &end).ok()
        }
    }
}

glib::wrapper! {
    pub struct TimeframePicker(ObjectSubclass<imp::TimeframePicker>)
        @extends gtk::Widget, adw::PreferencesGroup,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl TimeframePicker {
    pub fn set_data(&self, all_day: bool, start: glib::DateTime, end: glib::DateTime) {
        self.imp().update_timeframe(TimeframeUpdate::Load {
            all_day,
            start,
            end,
        });
    }

    pub fn commit(&self) {
        self.imp().update_timeframe(TimeframeUpdate::Commit);
    }
}
