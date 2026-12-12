//! Copy effective font options for the shared number-metrics key.
//!
//! PangoCairo exposes this getter through its FFI, but not yet through a safe wrapper. Keep the
//! options in the key: a context serial change alone must not reuse differently measured metrics.

use adw::prelude::*;
use gtk::{cairo, pango};

pub(super) fn font_options(context: &pango::Context) -> Option<cairo::FontOptions> {
    // SAFETY: the returned nullable options are borrowed from the live context. from_glib_none
    // copies the boxed font options, so the cache key cannot change with the source context.
    unsafe {
        let options = pangocairo::ffi::pango_cairo_context_get_font_options(context.as_ptr());
        if options.is_null() {
            None
        } else {
            Some(glib::translate::from_glib_none(options))
        }
    }
}
