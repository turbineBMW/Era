//! Day-number text and its typography-dependent geometry.
//!
//! Grids with the same typography share their number metrics through a small cache of weak
//! entries, so a month change never reshapes all 31 numbers.

use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::{Rc, Weak},
};

use gtk::{pango, prelude::*};

use crate::utils::WeekDay;

const CACHE_LIMIT: usize = 32;
const COLUMNS: i32 = 7;
const ROWS: i32 = 6;
const SCALE: i32 = pango::SCALE;

/// Returns the six tab-separated rows of a month, keeping only the days accepted by `include`.
///
/// Every row has the same tabs whatever it contains, so text built with different filters lines
/// up exactly.
pub(super) fn month_text(
    year: i32,
    month: i32,
    week_start: WeekDay,
    include: impl Fn(i32) -> bool,
) -> String {
    let first = jiff::civil::date(year as i16, month as i8, 1);
    let offset = (first.weekday().to_monday_zero_offset() as i32 + 7 - week_start as i32) % 7;
    let days = 1..=first.days_in_month() as i32;
    let mut text = String::new();
    for row in 0..ROWS {
        if row != 0 {
            text.push('\n');
        }
        for column in 0..COLUMNS {
            text.push('\t');
            let day = row * COLUMNS + column - offset + 1;
            if days.contains(&day) && include(day) {
                text.push_str(&day.to_string());
            }
        }
        // End every row, even an empty one, on the same boundary.
        text.push('\t');
    }
    text
}

/// Attributes of day text that don't depend on the grid's geometry.
pub(super) fn base_attributes() -> pango::AttrList {
    let attributes = pango::AttrList::new();
    // Tabular digits, like the `numeric` style class. CSS font features don't reach a widget's
    // own layouts.
    attributes.insert(pango::AttrFontFeatures::new("tnum"));
    attributes
}

/// Everything in a Pango context that can change the size of a number.
#[derive(Debug, PartialEq)]
struct Typography {
    font_map: Option<pango::FontMap>,
    font_map_serial: u32,
    font: Option<pango::FontDescription>,
    language: Option<pango::Language>,
    direction: pango::Direction,
    gravity: pango::Gravity,
    gravity_hint: pango::GravityHint,
    matrix: Option<[f64; 6]>,
    round_positions: bool,
    resolution: f64,
    font_rendering: FontRendering,
}

impl Typography {
    fn new(context: &pango::Context, settings: &gtk::Settings) -> Self {
        let font_map = context.font_map();
        Self {
            font_map_serial: font_map.as_ref().map_or(0, |map| map.serial()),
            font_map,
            font: context.font_description(),
            language: context.language(),
            direction: context.base_dir(),
            gravity: context.gravity(),
            gravity_hint: context.gravity_hint(),
            matrix: context
                .matrix()
                .map(|m| [m.xx(), m.xy(), m.yx(), m.yy(), m.x0(), m.y0()]),
            round_positions: context.is_round_glyph_positions(),
            resolution: pangocairo::functions::context_get_resolution(context),
            font_rendering: FontRendering::new(settings),
        }
    }
}

/// The settings GTK derives a widget's font options from. Hinting can change measured number
/// extents.
///
/// This assumes Era never overrides a widget's font options, which is deprecated.
#[derive(Debug, PartialEq)]
enum FontRendering {
    Automatic,
    Manual {
        antialias: i32,
        hinting: i32,
        hint_style: Option<glib::GString>,
        hint_metrics: bool,
    },
}

impl FontRendering {
    fn new(settings: &gtk::Settings) -> Self {
        match settings.gtk_font_rendering() {
            gtk::FontRendering::Manual => Self::Manual {
                antialias: settings.gtk_xft_antialias(),
                hinting: settings.gtk_xft_hinting(),
                hint_style: settings.gtk_xft_hintstyle(),
                hint_metrics: settings.is_gtk_hint_font_metrics(),
            },
            // GTK then uses fixed font options.
            _ => Self::Automatic,
        }
    }
}

/// The size of the box that fits every day number, from 1 to 31.
#[derive(Debug)]
pub(super) struct NumberMetrics {
    typography: Typography,
    width: i32,
    height: i32,
}

thread_local! {
    static METRICS: RefCell<VecDeque<Weak<NumberMetrics>>> = const { RefCell::new(VecDeque::new()) };
}

impl NumberMetrics {
    pub fn shared(context: &pango::Context, settings: &gtk::Settings) -> Rc<Self> {
        let typography = Typography::new(context, settings);
        METRICS.with_borrow_mut(|cache| {
            cache.retain(|entry| entry.strong_count() > 0);
            if let Some(metrics) = cache
                .iter()
                .filter_map(Weak::upgrade)
                .find(|metrics| metrics.typography == typography)
            {
                return metrics;
            }
            let layout = pango::Layout::new(context);
            layout.set_attributes(Some(&base_attributes()));
            let mut width = 0;
            let mut height = 0;
            for number in 1..=31 {
                layout.set_text(&number.to_string());
                let (ink, logical) = layout.extents();
                width = width.max(centered_extent(
                    ink.x(),
                    ink.width(),
                    logical.x(),
                    logical.width(),
                ));
                height = height.max(centered_extent(
                    ink.y(),
                    ink.height(),
                    logical.y(),
                    logical.height(),
                ));
            }
            let metrics = Rc::new(Self {
                typography,
                width: (width + SCALE - 1) / SCALE,
                height: (height + SCALE - 1) / SCALE,
            });
            if cache.len() == CACHE_LIMIT {
                cache.pop_front();
            }
            cache.push_back(Rc::downgrade(&metrics));
            metrics
        })
    }
}

// Keep the logical center, but reserve enough room for ink overhangs on either side.
fn centered_extent(ink: i32, ink_size: i32, logical: i32, logical_size: i32) -> i32 {
    let center = 2 * logical + logical_size;
    logical_size
        .max((2 * ink - center).abs())
        .max((2 * (ink + ink_size) - center).abs())
}

/// The fixed 7×6 layout of a month: one box per day, separated by gaps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GridGeometry {
    day_width: i32,
    day_height: i32,
    gap: i32,
}

impl GridGeometry {
    pub fn new(metrics: &NumberMetrics, gap: i32) -> Self {
        Self {
            day_width: metrics.width,
            day_height: metrics.height,
            gap,
        }
    }

    pub fn gap(self) -> i32 {
        self.gap
    }

    pub fn width(self) -> i32 {
        COLUMNS * self.day_width + (COLUMNS - 1) * self.gap
    }

    pub fn height(self) -> i32 {
        ROWS * self.row_pitch() - self.gap
    }

    fn row_pitch(self) -> i32 {
        self.day_height + self.gap
    }

    /// Centers each column's numbers in its box, then ends the row on the grid's edge.
    pub fn tabs(self) -> pango::TabArray {
        let mut tabs = pango::TabArray::new(COLUMNS + 1, false);
        for column in 0..COLUMNS {
            let mut center =
                column * (self.day_width + self.gap) * SCALE + self.day_width * SCALE / 2;
            if column == COLUMNS - 1 {
                // Pango skips the edge tab if a full-width number ends exactly on it.
                center -= 1;
            }
            tabs.set_tab(column, pango::TabAlign::Center, center);
        }
        tabs.set_tab(COLUMNS, pango::TabAlign::Left, self.width() * SCALE);
        tabs
    }

    /// Gives every row the height of a day box plus one gap.
    ///
    /// The gap is split above and below each line, so the text is drawn half a gap higher.
    pub fn attributes(self) -> pango::AttrList {
        let attributes = base_attributes();
        attributes.insert(pango::AttrInt::new_line_height_absolute(
            self.row_pitch() * SCALE,
        ));
        attributes
    }
}
