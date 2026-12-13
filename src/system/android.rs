use glib::{DateTime, TimeZone, prelude::*};
use gtk::subclass::prelude::*;

use super::{System, SystemImpl};

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct AndroidSystem {}

    #[glib::object_subclass]
    impl ObjectSubclass for AndroidSystem {
        const NAME: &'static str = "EraAndroidSystem";
        type Type = super::AndroidSystem;
        type ParentType = System;
    }

    impl ObjectImpl for AndroidSystem {
        fn constructed(&self) {
            self.parent_constructed();

            let now = DateTime::now_local().unwrap();
            self.obj().upcast_ref::<System>().set_datetime(now);
        }
    }

    impl SystemImpl for AndroidSystem {}
}

glib::wrapper! {
    /// API to access system state on Android.
    pub struct AndroidSystem(ObjectSubclass<imp::AndroidSystem>)
        @extends System;
}

impl AndroidSystem {
    pub fn new() -> Self {
        glib::Object::new()
    }
}

impl Default for AndroidSystem {
    fn default() -> Self {
        Self::new()
    }
}
