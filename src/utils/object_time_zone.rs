use std::{cell::OnceCell, marker::PhantomData};

use adw::{prelude::*, subclass::prelude::*};
use glib::TimeZone;

mod imp {
    use super::*;

    #[derive(Debug, Default, glib::Properties)]
    #[properties(wrapper_type = super::ObjectTimeZone)]
    pub struct ObjectTimeZone {
        #[property(get, set, construct_only)]
        time_zone: OnceCell<TimeZone>,
        #[property(get = Self::identifier)]
        identifier: PhantomData<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ObjectTimeZone {
        const NAME: &'static str = "ObjectTimeZone";
        type Type = super::ObjectTimeZone;
        type ParentType = glib::Object;
    }

    #[glib::derived_properties]
    impl ObjectImpl for ObjectTimeZone {}

    #[gtk::template_callbacks]
    impl ObjectTimeZone {
        fn identifier(&self) -> String {
            self.time_zone
                .get()
                .unwrap()
                .identifier()
                .to_string()
                .replace('_', " ")
        }
    }
}

glib::wrapper! {
    pub struct ObjectTimeZone(ObjectSubclass<imp::ObjectTimeZone>);
}

impl ObjectTimeZone {
    pub fn new(time_zone: TimeZone) -> Self {
        glib::Object::builder()
            .property("time_zone", time_zone)
            .build()
    }
}
