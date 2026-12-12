//! Native-label calendar text and shared, typography-dependent geometry.
//!
//! Only weak entries live in the thread-local cache. Grids share metrics, not Pango layouts or
//! widgets. Changing a month's text never reshapes all 31 numbers for measurement.

use std::{
    cell::RefCell,
    collections::VecDeque,
    ops::Range,
    rc::{Rc, Weak},
};

use gtk::{pango, prelude::*};

use crate::utils::WeekDay;

use super::context;

const CACHE_LIMIT: usize = 32;
const COLUMNS: i32 = 7;
const ROWS: i32 = 6;
const SCALE: i32 = pango::SCALE;

pub(super) struct MonthText {
    pub text: String,
    pub days: Vec<Range<u32>>,
}

impl MonthText {
    pub fn new(year: i32, month: i32, week_start: WeekDay) -> Self {
        let first = jiff::civil::date(year as i16, month as i8, 1);
        let week_start = match week_start {
            WeekDay::Monday => 0,
            WeekDay::Tuesday => 1,
            WeekDay::Wednesday => 2,
            WeekDay::Thursday => 3,
            WeekDay::Friday => 4,
            WeekDay::Saturday => 5,
            WeekDay::Sunday => 6,
        };
        let start = (first.weekday().to_monday_zero_offset() as usize + 7 - week_start) % 7;
        let length = first.days_in_month() as usize;
        let mut text = String::new();
        let mut days = Vec::with_capacity(length);
        for row in 0..ROWS as usize {
            if row != 0 {
                text.push('\n');
            }
            for index in row * COLUMNS as usize..(row + 1) * COLUMNS as usize {
                text.push('\t');
                if (start..start + length).contains(&index) {
                    let begin = text.len() as u32;
                    text.push_str(&(index - start + 1).to_string());
                    days.push(begin..text.len() as u32);
                }
            }
            // Even an entirely empty row must reach the same right/left boundary.
            text.push('\t');
        }
        Self { text, days }
    }
}

#[derive(Debug, PartialEq)]
struct Typography {
    display: gdk::Display,
    font_map: Option<pango::FontMap>,
    font_map_serial: u32,
    context_font: Option<pango::FontDescription>,
    layout_font: Option<pango::FontDescription>,
    attributes: pango::AttrList,
    language: Option<pango::Language>,
    direction: pango::Direction,
    gravity: pango::Gravity,
    gravity_hint: pango::GravityHint,
    matrix: Option<[f64; 6]>,
    round_positions: bool,
    resolution: f64,
    // Compared in the cache key: font hinting can change measured number extents.
    font_options: Option<gtk::cairo::FontOptions>,
    scale: i32,
    surface_scale: Option<f64>,
}

impl Typography {
    fn new(label: &gtk::Label, source: &pango::Layout, attributes: pango::AttrList) -> Self {
        let context = source.context();
        let font_map = context.font_map();
        Self {
            display: label.display(),
            font_map_serial: font_map.as_ref().map_or(0, |map| map.serial()),
            font_map,
            context_font: context.font_description(),
            layout_font: source.font_description(),
            attributes,
            language: context.language(),
            direction: context.base_dir(),
            gravity: context.gravity(),
            gravity_hint: context.gravity_hint(),
            matrix: context
                .matrix()
                .map(|m| [m.xx(), m.xy(), m.yx(), m.yy(), m.x0(), m.y0()]),
            round_positions: context.is_round_glyph_positions(),
            resolution: pangocairo::functions::context_get_resolution(&context),
            font_options: context::font_options(&context),
            scale: label.scale_factor(),
            surface_scale: surface_scale(label),
        }
    }
}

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
    pub fn shared(label: &gtk::Label) -> Rc<Self> {
        // GtkLabel's layout is borrowed state. A Rust clone only refs it; copy() is required before
        // stripping our line-height/highlight attributes or setting the individual number text.
        let source = label.layout().copy();
        let attributes = pango::AttrList::new();
        if let Some(effective) = source.attributes() {
            // Rebuild rather than filtering a shared AttrList in place. Even Layout::copy() may
            // retain its AttrList, and Pango distinguishes some empty-but-filtered lists in equal().
            for attribute in effective.attributes() {
                if !matches!(
                    attribute.type_(),
                    pango::AttrType::LineHeight
                        | pango::AttrType::AbsoluteLineHeight
                        | pango::AttrType::LetterSpacing
                        | pango::AttrType::Foreground
                        | pango::AttrType::ForegroundAlpha
                ) {
                    attributes.insert(attribute);
                }
            }
        }
        // CSS attributes are still supplied by GtkLabel; never freeze them into set_attributes().
        // Foreground and line-height do not participate in the number-font cache key.
        let typography = Typography::new(label, &source, attributes);
        METRICS.with_borrow_mut(|cache| {
            cache.retain(|entry| entry.strong_count() > 0);
            if let Some(metrics) = cache
                .iter()
                .filter_map(Weak::upgrade)
                .find(|metrics| metrics.typography == typography)
            {
                return metrics;
            }
            source.set_attributes(Some(&typography.attributes));
            source.set_width(-1);
            source.set_height(-1);
            source.set_ellipsize(pango::EllipsizeMode::None);
            source.set_spacing(0);
            source.set_line_spacing(0.0);
            let mut width = 0;
            let mut height = 0;
            for number in 1..=31 {
                source.set_text(&number.to_string());
                let (ink, logical) = source.extents();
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

#[derive(Clone, Copy, Debug)]
pub(super) struct GridGeometry {
    day_width: i32,
    day_height: i32,
    pub gap: i32,
}

impl GridGeometry {
    pub fn new(metrics: &NumberMetrics, gap: i32) -> Self {
        Self {
            day_width: metrics.width,
            day_height: metrics.height,
            gap,
        }
    }

    pub fn tab_geometry(self) -> (i32, i32) {
        (self.day_width, self.gap)
    }

    pub fn width(self) -> i32 {
        COLUMNS * self.day_width + (COLUMNS - 1) * self.gap
    }

    pub fn row_pitch(self) -> i32 {
        self.day_height + self.gap
    }

    pub fn height(self) -> i32 {
        ROWS * self.row_pitch() - self.gap
    }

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
}

// Keep the logical center, but reserve enough room for ink overhangs on either side.
fn centered_extent(ink: i32, ink_size: i32, logical: i32, logical_size: i32) -> i32 {
    let center = 2 * logical + logical_size;
    logical_size
        .max((2 * ink - center).abs())
        .max((2 * (ink + ink_size) - center).abs())
}

#[derive(Debug, PartialEq)]
pub(super) struct DayAttributes {
    pub row_pitch: i32,
    pub highlight: Option<(Range<u32>, gdk::RGBA)>,
}

impl DayAttributes {
    pub fn accent(&self) -> Option<gdk::RGBA> {
        self.highlight.as_ref().map(|(_, color)| *color)
    }

    pub fn to_pango(&self) -> pango::AttrList {
        let attributes = pango::AttrList::new();
        attributes.insert(pango::AttrInt::new_line_height_absolute(
            self.row_pitch * SCALE,
        ));
        // Letter spacing also affects the tabs and can push rows past their grid edge.
        attributes.insert(pango::AttrInt::new_letter_spacing(0));
        if let Some((range, color)) = &self.highlight {
            let channel = |value: f32| (value.clamp(0.0, 1.0) * u16::MAX as f32).round() as u16;
            let mut foreground = pango::AttrColor::new_foreground(
                channel(color.red()),
                channel(color.green()),
                channel(color.blue()),
            );
            foreground.set_start_index(range.start);
            foreground.set_end_index(range.end);
            attributes.insert(foreground);
            // GTK interprets zero as default opacity, not transparency. Use the smallest
            // explicit opacity instead, keeping the day text and its advance intact.
            let mut alpha = pango::AttrInt::new_foreground_alpha(channel(color.alpha()).max(1));
            alpha.set_start_index(range.start);
            alpha.set_end_index(range.end);
            attributes.insert(alpha);
        }
        attributes
    }
}

/// Cheap measurement-time guard for typography changes. A width-only allocation leaves the
/// fixed-size label and these serials alone. Today's accent is tracked separately: its color can
/// change without GTK requesting measurement.
#[derive(Debug, PartialEq)]
pub(super) struct StyleStamp {
    layout: pango::Layout,
    layout_serial: u32,
    context_serial: u32,
    font_map_serial: u32,
    scale: i32,
    surface_scale: Option<f64>,
    direction: gtk::TextDirection,
}

impl StyleStamp {
    pub fn new(label: &gtk::Label) -> Self {
        let layout = label.layout();
        let context = layout.context();
        Self {
            layout_serial: layout.serial(),
            context_serial: context.serial(),
            font_map_serial: context.font_map().as_ref().map_or(0, |map| map.serial()),
            scale: label.scale_factor(),
            surface_scale: surface_scale(label),
            direction: label.direction(),
            layout,
        }
    }
}

fn surface_scale(label: &gtk::Label) -> Option<f64> {
    label
        .native()
        .and_then(|native| native.surface())
        .map(|surface| surface.scale())
}
