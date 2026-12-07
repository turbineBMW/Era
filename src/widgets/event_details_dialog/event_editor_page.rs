use std::cell::RefCell;

use adw::{prelude::*, subclass::prelude::*};
use clepsydre::{Event, prelude::*};
use glib::clone;
use tracing::{debug, warn};

use crate::{
    spawn,
    utils::TemplateCallbacks,
    widgets::components::{CalendarComboRow, ErrorDialog, LoadingButton, TimeframePicker},
};

use super::EventDetailsDialog;

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(file = "data/resources/ui/event_details_dialog/event_editor_page.blp")]
    #[properties(wrapper_type = super::EventEditorPage)]
    pub struct EventEditorPage {
        #[property(get, set = Self::set_event, nullable, explicit_notify)]
        event: RefCell<Option<Event>>,

        #[template_child]
        toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        cancel: TemplateChild<gtk::Button>,
        #[template_child]
        save: TemplateChild<LoadingButton>,
        #[template_child]
        name: TemplateChild<adw::EntryRow>,
        #[template_child]
        location: TemplateChild<adw::EntryRow>,
        #[template_child]
        conference: TemplateChild<adw::EntryRow>,
        #[template_child]
        calendar_choice: TemplateChild<CalendarComboRow>,
        #[template_child]
        timeframe_picker: TemplateChild<TimeframePicker>,
        #[template_child]
        description: TemplateChild<adw::EntryRow>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for EventEditorPage {
        const NAME: &'static str = "EventEditorPage";
        type Type = super::EventEditorPage;
        type ParentType = adw::NavigationPage;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
            TemplateCallbacks::bind_template_callbacks(klass);

            klass.install_action("event-editor.save", None, |obj, _, _| {
                let imp = obj.imp();

                spawn!(clone!(
                    #[weak]
                    imp,
                    async move {
                        imp.update_event().await;
                    }
                ));
            });
            klass.add_binding_action(
                gdk::Key::S,
                gdk::ModifierType::CONTROL_MASK,
                "event-editor.save",
            );

            klass.install_action(
                "event-editor.show-error",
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
    impl ObjectImpl for EventEditorPage {
        fn constructed(&self) {
            self.parent_constructed();

            self.obj().connect_showing(|obj| {
                let imp = obj.imp();

                let event = obj.event().expect("event should be initialized");
                let timeframe = event.timeframe();
                let all_day = timeframe.is_all_day();
                let start = timeframe.start();
                let end = timeframe.end();

                let end = if all_day {
                    end.add_days(-1).unwrap()
                } else {
                    end
                };

                imp.name.set_text(&event.name());
                imp.location.set_text(&event.location());
                imp.conference.set_text(&event.conference());
                imp.timeframe_picker.set_data(all_day, start, end);
                imp.calendar_choice.set_selected_calendar(&event.calendar());
                imp.description.set_text(&event.description());

                imp.update_save_action();
            });
        }
    }

    impl WidgetImpl for EventEditorPage {}
    impl NavigationPageImpl for EventEditorPage {}

    #[gtk::template_callbacks]
    impl EventEditorPage {
        fn set_event(&self, event: Option<Event>) {
            if event == *self.event.borrow() {
                return;
            }

            self.toast_overlay.dismiss_all();
            self.event.replace(event);

            self.obj().notify_event();
        }

        #[template_callback]
        fn update_save_action(&self) {
            let name = self.name.text();

            let enabled = !name.trim().is_empty();

            self.obj().action_set_enabled("event-editor.save", enabled);
        }

        fn set_locked(&self, locked: bool) {
            let obj = self.obj();
            let unlocked = !locked;

            if let Some(dialog) = obj
                .ancestor(adw::Dialog::static_type())
                .and_downcast::<adw::Dialog>()
            {
                dialog.set_can_close(unlocked);
            }

            if let Some(navigation_view) = obj
                .ancestor(adw::NavigationView::static_type())
                .and_downcast::<adw::NavigationView>()
            {
                navigation_view.action_set_enabled("navigation.pop", unlocked);
            }

            obj.action_set_enabled("event-editor.save", unlocked);
            obj.set_can_pop(unlocked);
            self.save.set_is_loading(locked);
            self.name.set_sensitive(unlocked);
            self.location.set_sensitive(unlocked);
            self.conference.set_sensitive(unlocked);
            self.calendar_choice.set_sensitive(unlocked);
            self.timeframe_picker.set_sensitive(unlocked);
            self.description.set_sensitive(unlocked);

            if unlocked {
                self.name.grab_focus();
            }
        }

        async fn update_event(&self) {
            let obj = self.obj();

            self.save.grab_focus();
            self.timeframe_picker.commit();
            self.toast_overlay.dismiss_all();

            let event = obj.event().expect("event should be initialized");
            let name = self.name.text();
            let description = self.description.text();
            let location = self.location.text();
            let conference = self.conference.text();
            let timeframe = self.timeframe_picker.timeframe();
            let calendar = self.calendar_choice.selected_calendar();

            assert!(!name.trim().is_empty());

            let Some(timeframe) = timeframe else {
                let toast = adw::Toast::new("The timeframe is invalid");
                self.toast_overlay.add_toast(toast);
                return;
            };

            self.set_locked(true);

            let old_name = event.name();
            let old_description = event.description();
            let old_location = event.location();
            let old_conference = event.conference();
            let old_timeframe = event.timeframe();

            if calendar == event.calendar() {
                let maybe_name = if name.trim() == old_name.trim() {
                    None
                } else {
                    Some(name.trim())
                };
                let maybe_description = if description.trim() == old_description.trim() {
                    None
                } else {
                    Some(description.trim())
                };
                let maybe_location = if location.trim() == old_location.trim() {
                    None
                } else {
                    Some(location.trim())
                };
                let maybe_conference = if conference.trim() == old_conference.trim() {
                    None
                } else {
                    Some(conference.trim())
                };
                let maybe_timeframe = if timeframe.equal(&old_timeframe) {
                    None
                } else {
                    Some(&timeframe)
                };

                match event
                    .try_update_future(
                        maybe_name,
                        maybe_description,
                        maybe_location,
                        maybe_conference,
                        maybe_timeframe,
                    )
                    .await
                {
                    Ok(()) => {
                        debug!("Event updated: {}", event.uri());
                        if let Some(navigation_view) = obj
                            .ancestor(adw::NavigationView::static_type())
                            .and_downcast::<adw::NavigationView>()
                        {
                            navigation_view.pop();
                        }
                    }
                    Err(error) => {
                        warn!("Failed to create event: {error}");

                        let toast = adw::Toast::new("An error occurred");
                        toast.set_button_label(Some("Details"));
                        toast.set_action_name(Some("event-editor.show-error"));
                        toast.set_action_target(Some(&error.message()));

                        self.toast_overlay.add_toast(toast);
                    }
                }
            } else {
                match calendar
                    .try_create_event_future(
                        &name,
                        &description,
                        &location,
                        &conference,
                        &timeframe,
                    )
                    .await
                {
                    Ok(new_event) => {
                        let details_dialog: EventDetailsDialog = obj
                            .ancestor(EventDetailsDialog::static_type())
                            .unwrap()
                            .downcast()
                            .unwrap();
                        details_dialog.set_event(Some(new_event));

                        match event.try_remove_future().await {
                            Ok(()) => {
                                debug!("Event updated: {}", event.uri());
                                if let Some(navigation_view) = obj
                                    .ancestor(adw::NavigationView::static_type())
                                    .and_downcast::<adw::NavigationView>()
                                {
                                    navigation_view.pop();
                                }
                            }
                            Err(error) => {
                                warn!("Failed to update event: {error}");

                                let toast = adw::Toast::new("An error occurred");
                                toast.set_button_label(Some("Details"));
                                toast.set_action_name(Some("event-editor.show-error"));
                                toast.set_action_target(Some(&error.message()));

                                self.toast_overlay.add_toast(toast);
                            }
                        };
                    }
                    Err(error) => {
                        warn!("Failed to update event: {error}");

                        let toast = adw::Toast::new("An error occurred");
                        toast.set_button_label(Some("Details"));
                        toast.set_action_name(Some("event-editor.show-error"));
                        toast.set_action_target(Some(&error.message()));

                        self.toast_overlay.add_toast(toast);
                    }
                }
            }

            self.set_locked(false);
        }
    }
}

glib::wrapper! {
    pub struct EventEditorPage(ObjectSubclass<imp::EventEditorPage>)
        @extends gtk::Widget, adw::NavigationPage,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}
