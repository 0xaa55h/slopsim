//! Colours, shapes and lettering of the whole interface: slate plates with bevelled edges, title
//! bars in the wine red of old coaches, and what is chosen in the ivory of enamel station signs.

use bevy_egui::egui::epaint::text::{FontData, FontDefinitions, FontTweak};
use bevy_egui::egui::style::ScrollStyle;
use bevy_egui::egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Margin, Rect, Shadow, Shape, Stroke, Visuals, pos2, vec2,
};
use std::sync::Arc;

pub const IVORY: Color32 = Color32::from_rgb(0xf1, 0xec, 0xdd);
pub const MUTED: Color32 = Color32::from_rgb(0xbc, 0xc3, 0xc5);
/// States of trains, as signals show them, and that of one which stands.
pub const GOING: Color32 = Color32::from_rgb(0x76, 0xcb, 0x79);
pub const WAITING: Color32 = Color32::from_rgb(0xf1, 0xba, 0x43);
pub const STANDING: Color32 = Color32::from_rgb(0xb2, 0xb5, 0xab);
/// What cannot be clicked now.
pub const FADED: Color32 = Color32::from_rgb(0x7d, 0x85, 0x89);

pub const PLATE: Color32 = Color32::from_rgb(0x4a, 0x52, 0x58);
pub const RAISED: Color32 = Color32::from_rgb(0x5e, 0x68, 0x6f);
pub const SUNKEN: Color32 = Color32::from_rgb(0x37, 0x3e, 0x43);
pub const INK: Color32 = Color32::from_rgb(0x22, 0x27, 0x2a);
pub const WINE: Color32 = Color32::from_rgb(0x7d, 0x2a, 0x35);
/// Behind pictures of vehicles, so that their dark bogies can be seen.
pub const DAYLIGHT: Color32 = Color32::from_rgb(0xa3, 0xad, 0xaf);

const TEXT: f32 = 14.0;
const SMALL: f32 = 13.0;
const BOLD: &str = "bold";

pub fn text_font() -> FontId {
    FontId::proportional(TEXT)
}

pub fn small_font() -> FontId {
    FontId::proportional(SMALL)
}

pub fn bold_font() -> FontId {
    FontId::new(TEXT, FontFamily::Name(BOLD.into()))
}

/// That of the game's name.
pub fn headline_font() -> FontId {
    FontId::new(54.0, FontFamily::Name(BOLD.into()))
}

/// Goes this share of the way to white.
pub fn lightened(color: Color32, by: f32) -> Color32 {
    let [r, g, b, _] = color.to_array().map(|part| (f32::from(part) + (255.0 - f32::from(part)) * by).round() as u8);
    Color32::from_rgb(r, g, b)
}

/// Takes this share of the brightness away.
pub fn darkened(color: Color32, by: f32) -> Color32 {
    let [r, g, b, _] = color.to_array().map(|part| (f32::from(part) * (1.0 - by)).round() as u8);
    Color32::from_rgb(r, g, b)
}

/// A plain face with one lit and one shaded edge, raised or, with the two swapped, sunken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    fill: Color32,
    lit: Color32,
    shade: Color32,
}

impl Face {
    pub fn raised(fill: Color32) -> Self {
        Self { fill, lit: lightened(fill, 0.22), shade: darkened(fill, 0.45) }
    }

    pub fn sunken(fill: Color32) -> Self {
        Self { fill, lit: darkened(fill, 0.45), shade: lightened(fill, 0.22) }
    }

    pub fn shape(self, rect: Rect) -> Shape {
        let (min, max) = (rect.min, rect.max);
        let part = |from, to, color| Shape::rect_filled(Rect::from_min_max(from, to), 0.0, color);
        Shape::Vec(vec![part(min, max, self.fill), self.edges(rect)])
    }

    /// Without what is between them.
    pub fn edges(self, rect: Rect) -> Shape {
        let (min, max) = (rect.min, rect.max);
        let part = |from, to, color| Shape::rect_filled(Rect::from_min_max(from, to), 0.0, color);
        Shape::Vec(vec![
            part(min, pos2(max.x, min.y + 1.0), self.lit),
            part(min, pos2(min.x + 1.0, max.y), self.lit),
            part(pos2(min.x, max.y - 1.0), max, self.shade),
            part(pos2(max.x - 1.0, min.y), max, self.shade),
        ])
    }
}

/// Gives the interface its fonts, from the next frame on, and its looks.
pub fn set_up(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, family, file| {
        fonts.font_data.insert(
            name.into(),
            Arc::new(FontData::from_static(file).tweak(FontTweak { hinting: Some(false), ..Default::default() })),
        );
        fonts.families.insert(family, vec![name.into()]);
    };
    let medium = include_bytes!("../../../../assets/fonts/BarlowSemiCondensed-Medium.ttf");
    add("medium", FontFamily::Proportional, medium);
    add("medium", FontFamily::Monospace, medium);
    let semi_bold = include_bytes!("../../../../assets/fonts/BarlowSemiCondensed-SemiBold.ttf");
    add("semi_bold", FontFamily::Name(BOLD.into()), semi_bold);
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            *font = text_font();
        }
        style.animation_time = 0.0;
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = vec2(0.0, 0.0);
        // That of tooltips.
        style.spacing.menu_margin = Margin::symmetric(8, 5);
        style.spacing.scroll = ScrollStyle {
            floating: false,
            bar_width: 10.0,
            bar_inner_margin: 0.0,
            bar_outer_margin: 0.0,
            foreground_color: false,
            ..ScrollStyle::solid()
        };
        style.visuals = visuals();
    });
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(IVORY);
    visuals.window_fill = INK;
    visuals.window_stroke = Stroke::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    // Behind scroll bars, and their handles.
    visuals.extreme_bg_color = SUNKEN;
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, RAISED),
        (&mut visuals.widgets.hovered, lightened(RAISED, 0.12)),
        (&mut visuals.widgets.active, lightened(RAISED, 0.12)),
    ] {
        (widget.bg_fill, widget.corner_radius, widget.expansion) = (fill, CornerRadius::ZERO, 0.0);
    }
    visuals.selection.bg_fill = IVORY.gamma_multiply(0.45);
    visuals.text_cursor.stroke = Stroke::new(1.0, IVORY);
    visuals
}
