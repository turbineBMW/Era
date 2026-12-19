use std::{cell::RefCell, fs::File, os::fd::AsFd};

use adw::{prelude::*, subclass::prelude::*};
use ashpd::{
    Uri,
    desktop::{
        file_chooser,
        open_uri::{OpenDirectoryRequest, OpenFileRequest},
    },
};
use clepsydre::{Event, prelude::*};
use glib::{DateTime, SignalHandlerId, clone};
use tracing::{debug, warn};

use crate::{
    spawn,
    system::ClockFormat,
    utils::{self, EventPropertiesPreset, TemplateCallbacks},
    widgets::components::{CalendarDisplayRow, ErrorDialog, LoadingButtonRow, QrCodeDialog},
};

mod attendee_list_row;
mod attendees_list_page;
mod event_editor_page;

use self::{
    attendee_list_row::AttendeeListRow, attendees_list_page::AttendeeListPage,
    event_editor_page::EventEditorPage,
};

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(file = "data/resources/ui/event_details_dialog/event_details_dialog.blp")]
    #[properties(wrapper_type = super::EventDetailsDialog)]
    pub struct EventDetailsDialog {
        #[property(get, set = Self::set_event, nullable, explicit_notify)]
        event: RefCell<Option<Event>>,

        #[template_child]
        navigation_view: TemplateChild<adw::NavigationView>,
        #[template_child]
        toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        more: TemplateChild<gtk::MenuButton>,
        #[template_child]
        edit: TemplateChild<gtk::Button>,
        #[template_child]
        delete: TemplateChild<LoadingButtonRow>,
        #[template_child]
        editor: TemplateChild<EventEditorPage>,
        #[template_child]
        qr_code_dialog: TemplateChild<QrCodeDialog>,

        event_removal_handler: RefCell<Option<SignalHandlerId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for EventDetailsDialog {
        const NAME: &'static str = "EventDetailsDialog";
        type Type = super::EventDetailsDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            AttendeeListRow::ensure_type();
            CalendarDisplayRow::ensure_type();

            klass.bind_template();
            klass.bind_template_callbacks();
            TemplateCallbacks::bind_template_callbacks(klass);

            klass.install_action("event-details-dialog.duplicate", None, |obj, _, _| {
                let imp = obj.imp();
                imp.duplicate();
            });

            klass.install_action("event-details-dialog.export", None, |obj, _, _| {
                let imp = obj.imp();
                spawn!(clone!(
                    #[weak]
                    imp,
                    async move {
                        imp.export().await;
                    }
                ));
            });

            klass.install_action("event-details-dialog.show-qr-code", None, |obj, _, _| {
                obj.imp().qr_code_dialog.present(Some(obj));
            });

            klass.install_action(
                "event-details-dialog.show-error",
                Some(&String::static_variant_type()),
                |obj, _, param| {
                    let error_message = &param
                        .and_then(glib::Variant::get::<String>)
                        .expect("The parameter should be a string");
                    let dialog = ErrorDialog::new(error_message);
                    dialog.present(Some(obj));
                },
            );
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for EventDetailsDialog {
        fn constructed(&self) {
            self.parent_constructed();

            self.obj().connect_closed(|obj| {
                let imp = obj.imp();

                imp.set_event(None);
                imp.navigation_view.pop_to_tag("details");
            });
        }
    }

    impl WidgetImpl for EventDetailsDialog {}
    impl AdwDialogImpl for EventDetailsDialog {}

    #[gtk::template_callbacks]
    impl EventDetailsDialog {
        fn set_event(&self, event: Option<Event>) {
            if event == *self.event.borrow() {
                return;
            }

            if let Some(old_event) = self.event.take() {
                let event_removal_handler = self.event_removal_handler.take().unwrap();
                old_event.disconnect(event_removal_handler);
            }

            self.toast_overlay.dismiss_all();

            if let Some(event) = &event {
                let event_removal_handler = event.connect_removed(clone!(
                    #[weak(rename_to = imp)]
                    self,
                    move |_| {
                        let obj = imp.obj().clone();
                        let dialogs = obj
                            .root()
                            .unwrap()
                            .downcast::<adw::ApplicationWindow>()
                            .unwrap()
                            .dialogs();
                        let index = dialogs
                            .iter::<adw::Dialog>()
                            .position(|dialog| dialog.unwrap() == obj)
                            .unwrap();
                        let dialogs_to_remove: Vec<_> = dialogs
                            .iter::<adw::Dialog>()
                            .skip(index)
                            .map(|dialog| dialog.unwrap())
                            .collect();
                        for dialog in dialogs_to_remove {
                            dialog.close();
                        }
                    }
                ));
                self.event_removal_handler
                    .replace(Some(event_removal_handler));
            };

            self.event.replace(event);

            self.obj().notify_event();
        }

        #[template_callback]
        fn dialog_grab_focus(&self) {
            self.obj().grab_focus();
        }

        #[template_callback]
        fn timeframe_label(
            &self,
            all_day: bool,
            start: DateTime,
            end: DateTime,
            today: DateTime,
            clock_format: ClockFormat,
        ) -> String {
            if all_day {
                let today = jiff::civil::Date::new(
                    today.year() as i16,
                    today.month() as i8,
                    today.day_of_month() as i8,
                )
                .unwrap();
                let start = jiff::civil::Date::new(
                    start.year() as i16,
                    start.month() as i8,
                    start.day_of_month() as i8,
                )
                .unwrap();
                let end = jiff::civil::Date::new(
                    end.year() as i16,
                    end.month() as i8,
                    end.day_of_month() as i8,
                )
                .unwrap()
                .yesterday()
                .unwrap();
                utils::all_day_timeframe_label(start.into(), end.into(), today.into())
            } else {
                let today_iana = today.timezone().identifier();
                let today_tz =
                    jiff::tz::TimeZone::get(today_iana.as_str()).unwrap_or(jiff::tz::TimeZone::UTC);
                let today = jiff::civil::DateTime::new(
                    today.year() as i16,
                    today.month() as i8,
                    today.day_of_month() as i8,
                    today.hour() as i8,
                    today.minute() as i8,
                    0,
                    0,
                )
                .unwrap()
                .to_zoned_datetime(today_tz)
                .unwrap();
                let start_iana = start.timezone().identifier();
                let start_tz =
                    jiff::tz::TimeZone::get(start_iana.as_str()).unwrap_or(jiff::tz::TimeZone::UTC);
                let start = jiff::civil::DateTime::new(
                    start.year() as i16,
                    start.month() as i8,
                    start.day_of_month() as i8,
                    start.hour() as i8,
                    start.minute() as i8,
                    0,
                    0,
                )
                .unwrap()
                .to_zoned_datetime(start_tz)
                .unwrap();
                let end_iana = end.timezone().identifier();
                let end_tz =
                    jiff::tz::TimeZone::get(end_iana.as_str()).unwrap_or(jiff::tz::TimeZone::UTC);
                let end = jiff::civil::DateTime::new(
                    end.year() as i16,
                    end.month() as i8,
                    end.day_of_month() as i8,
                    end.hour() as i8,
                    end.minute() as i8,
                    0,
                    0,
                )
                .unwrap()
                .to_zoned_datetime(end_tz)
                .unwrap();
                utils::timeslot_timeframe_label(start, end, today, clock_format)
            }
        }

        #[template_callback]
        fn conference_is_a_uri(&self, conference: &str) -> bool {
            url::Url::parse(conference).is_ok()
        }

        async fn export(&self) {
            let event = self.obj().event().expect("event should be initialized");
            let ics_content = event.to_string_for_ics().unwrap();

            let request = match file_chooser::SelectedFiles::save_file()
                .title("Export Event")
                .accept_label("Export")
                .current_name(format!("{}.ics", event.name()).as_str())
                .modal(true)
                .filter(file_chooser::FileFilter::new("iCalendar").glob("*.ics"))
                .send()
                .await
            {
                Ok(request) => request,
                Err(e) => {
                    warn!("Failed to save file: {}", e);
                    return;
                }
            };

            let Ok(files) = request.response() else {
                return;
            };

            let Some(file_uri) = files.uris().first() else {
                return;
            };

            let file = gio::File::for_uri(file_uri.as_str());
            file.replace_contents_future(
                ics_content,
                None,
                false,
                gio::FileCreateFlags::REPLACE_DESTINATION,
            )
            .await
            .unwrap();

            self.toast_overlay.dismiss_all();
            let toast = adw::Toast::new("Event exported");
            toast.set_button_label(Some("Open Folder"));
            toast.connect_button_clicked(move |_toast| {
                let path = file.path().unwrap();
                let file = File::open(&path).unwrap();

                spawn!(async move {
                    let _ = OpenDirectoryRequest::default().send(&file.as_fd()).await;
                });
            });
            self.toast_overlay.add_toast(toast);
        }

        #[template_callback]
        async fn open_map(&self) {
            let location = self
                .event
                .borrow()
                .clone()
                .expect("event should be set")
                .location();
            let uri = Uri::parse(&location)
                .or_else(|_error| Uri::parse(&format!("geo:0,0?q={}", location)))
                .expect("should be a geo URI");
            match OpenFileRequest::default().send_uri(&uri).await {
                Ok(_) => {
                    debug!("Map opened with URL: {uri}");
                }
                Err(error) => {
                    warn!("Failed to open map: {error}");
                    self.toast_overlay.dismiss_all();

                    let toast = adw::Toast::new("An error occurred");
                    toast.set_button_label(Some("Details"));
                    toast.set_action_name(Some("event-details-dialog.show-error"));
                    toast.set_action_target(Some(&error.to_string()));

                    self.toast_overlay.add_toast(toast);
                }
            }
        }

        #[template_callback]
        async fn join(&self) {
            let event = self.obj().event().expect("event should be initialized");
            let uri = Uri::parse(&event.conference())
                .expect("join should not be callable if conference is not a URI");
            match OpenFileRequest::default().send_uri(&uri).await {
                Ok(_) => {}
                Err(err) => {
                    warn!("Failed to open file: {err}");
                    self.toast_overlay.dismiss_all();
                    let toast = adw::Toast::new("The conference could not be opened");
                    self.toast_overlay.add_toast(toast);
                }
            }
        }

        #[template_callback]
        fn open_attendees_details(&self, row: &AttendeeListRow) {
            let attendees_list_page =
                AttendeeListPage::new(&self.obj().event(), row.attendee_type_selection());
            attendees_list_page.set_title(&row.title());
            self.navigation_view.push(&attendees_list_page);
        }

        #[template_callback]
        fn edit(&self) {
            self.navigation_view.push_by_tag("editor");
        }

        #[template_callback]
        async fn delete(&self) {
            let obj = self.obj();

            self.toast_overlay.dismiss_all();

            let event = obj.event().expect("event should be initialized");

            obj.set_can_close(false);
            self.more.set_sensitive(false);
            self.delete.set_is_loading(true);
            self.edit.set_sensitive(false);

            match event.try_remove_future().await {
                Ok(()) => {
                    debug!("Event removed: {}", event.uri());
                    obj.force_close();
                }
                Err(error) => {
                    warn!("Failed to remove event: {}", error);

                    let toast = adw::Toast::new("An error occurred");
                    toast.set_button_label(Some("Details"));
                    toast.set_action_name(Some("event-details-dialog.show-error"));
                    toast.set_action_target(Some(&error.message()));

                    self.toast_overlay.add_toast(toast);
                }
            }

            obj.set_can_close(true);
            self.more.set_sensitive(true);
            self.delete.set_is_loading(false);
            self.edit.set_sensitive(true);
        }

        fn duplicate(&self) {
            let event = self.obj().event().expect("event should be initialized");
            let timeframe = event.timeframe();

            let name = event.name().to_string();
            let description = event.description().to_string();
            let location = event.location().to_string();
            let conference = event.conference().to_string();
            let all_day = timeframe.is_all_day();
            let start_glib = timeframe.start();
            let end_glib = timeframe.end();

            let start_tzid = start_glib.timezone().identifier();
            let start_jiff_tz = jiff::tz::TimeZone::get(&start_tzid).unwrap();
            let start = jiff::civil::Date::new(
                start_glib.year() as i16,
                start_glib.month() as i8,
                start_glib.day_of_month() as i8,
            )
            .unwrap()
            .to_zoned_datetime(start_jiff_tz)
            .unwrap()
            .with()
            .hour(start_glib.hour() as i8)
            .minute(start_glib.minute() as i8)
            .build()
            .unwrap()
            .to_string();

            let end_tzid = end_glib.timezone().identifier();
            let end_jiff_tz = jiff::tz::TimeZone::get(&end_tzid).unwrap();
            let end = jiff::civil::Date::new(
                end_glib.year() as i16,
                end_glib.month() as i8,
                end_glib.day_of_month() as i8,
            )
            .unwrap()
            .to_zoned_datetime(end_jiff_tz)
            .unwrap()
            .with()
            .hour(end_glib.hour() as i8)
            .minute(end_glib.minute() as i8)
            .build()
            .unwrap();

            let end = if all_day {
                end.yesterday().unwrap().to_string()
            } else {
                end.to_string()
            };

            let preset = EventPropertiesPreset {
                name,
                description,
                location,
                conference,
                all_day,
                start,
                end,
            };

            let _ = self
                .obj()
                .activate_action("win.create-event", Some(&preset.to_variant()));
        }
    }
}

glib::wrapper! {
    pub struct EventDetailsDialog(ObjectSubclass<imp::EventDetailsDialog>)
        @extends gtk::Widget, adw::Dialog,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}
