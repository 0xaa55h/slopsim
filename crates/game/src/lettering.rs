//! One picture that holds every letter and logo on vehicles, boards and signs. With it, whatever
//! is written on a model takes a single draw call.

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType,
};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use glam::Vec2;
use resvg::tiny_skia::{FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, PremultipliedColorU8, Stroke, Transform};
use resvg::usvg;
use std::collections::HashMap;
use std::sync::LazyLock;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/OpenSans-SemiBold.ttf");
/// Pixels for the height that text is given.
const LETTER_SIZE: f32 = 64.0;
const SIDE: u32 = 2048;
/// Empty pixels around everything, so that the smaller copies used from far away do not run into
/// each other. There are no copies in which it would be less than half a pixel.
const MARGIN: u32 = 8;
const LEVELS: u32 = 5;

/// How thick strokes are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Weight {
    #[default]
    Usual,
    Bold,
    Heavy,
}

impl Weight {
    const ALL: [Self; 3] = [Self::Usual, Self::Bold, Self::Heavy];

    /// What is added to the thickness, for a letter one unit high.
    fn extra(self) -> f32 {
        match self {
            Self::Usual => 0.0,
            Self::Bold => 0.6 / 16.0,
            Self::Heavy => 1.0 / 16.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Left,
    #[default]
    Middle,
    Right,
}

/// What letters look like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// How wide they are, compared with what is usual for the font. The gaps between them grow if they are narrow, as
    /// they stand as far apart as usual.
    pub width: f32,
    /// How far they lean to the right for each unit of height.
    pub slant: f32,
    pub weight: Weight,
    pub align: Align,
}

impl Style {
    pub const USUAL: Self = Self { width: 1.0, slant: 0.0, weight: Weight::Usual, align: Align::Middle };

    /// Narrow and bold, like most lettering on vehicles.
    pub const fn narrow(width: f32) -> Self {
        Self { width, weight: Weight::Bold, ..Self::USUAL }
    }

    pub const fn heavy() -> Self {
        Self { weight: Weight::Heavy, ..Self::USUAL }
    }

    /// Begins at the given place instead of having its middle there.
    pub const fn left(self) -> Self {
        Self { align: Align::Left, ..self }
    }

    pub const fn right(self) -> Self {
        Self { align: Align::Right, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    CeskeDrahy,
    /// Drawn with the stripes that it crosses.
    CeskeDrahyStriped,
    CargoLeft,
    CargoRight,
    DeutscheBahn,
    VectronCities,
    VectronSlogan,
    VectronMap,
    /// As it was before 2007.
    CeskeDrahyOld,
}

/// A rectangle of the picture, from its upper left to its lower right corner, as shares of its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub from: Vec2,
    pub to: Vec2,
}

/// A letter's place in the picture and in its line. Lengths are for text one unit high.
#[derive(Clone, Copy, Debug)]
struct Glyph {
    /// None for a space.
    ink: Option<Ink>,
    /// To the next letter.
    advance: f32,
}

#[derive(Clone, Copy, Debug)]
struct Ink {
    area: Area,
    /// From the start of the letter on its line to the lower left corner.
    low: Vec2,
    high: Vec2,
}

/// A piece of the picture to be shown: its corners are given anticlockwise from the lower left.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub corners: [Vec2; 4],
    pub area: Area,
}

pub struct Atlas {
    glyphs: HashMap<(char, Weight), Glyph>,
    /// Areas and how many times higher than wide they are, in the order of `Picture`.
    pictures: Vec<(Area, f32)>,
    /// From the middle of a line down to where letters stand.
    below_middle: f32,
    line_height: f32,
    pixels: Vec<u8>,
}

/// Made when it is first needed.
pub fn atlas() -> &'static Atlas {
    static ATLAS: LazyLock<Atlas> = LazyLock::new(Atlas::draw);
    &ATLAS
}

impl Atlas {
    /// Where the letters of a text go that has its middle, or that of one of its sides, at zero.
    pub fn text(&self, text: &str, height: f32, style: Style) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let last = text.lines().count().saturating_sub(1) as f32;
        for (i, line) in text.lines().enumerate() {
            let first = pieces.len();
            let mut pen = 0.0;
            for letter in line.chars() {
                let glyph = |letter, weight| self.glyphs.get(&(letter, weight));
                let glyph = glyph(letter, style.weight).or_else(|| glyph(letter, Weight::Usual));
                let Some(glyph) = glyph.or_else(|| self.glyphs.get(&('?', Weight::Usual))) else { continue };
                if let Some(Ink { area, low, high }) = glyph.ink {
                    let corners = [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)];
                    let corners = corners.map(|c| Vec2::new(pen + c.x * style.width + c.y * style.slant, c.y));
                    pieces.push(Piece { corners, area });
                }
                pen += glyph.advance;
            }
            let back = match style.align {
                Align::Left => 0.0,
                Align::Middle => pen / 2.0,
                Align::Right => pen,
            };
            let up = (last / 2.0 - i as f32) * self.line_height - self.below_middle;
            for corner in pieces[first..].iter_mut().flat_map(|piece| &mut piece.corners) {
                *corner = (*corner + Vec2::new(-back, up)) * height;
            }
        }
        pieces
    }

    /// A picture around zero.
    pub fn picture(&self, picture: Picture, width: f32) -> Piece {
        let (area, shape) = self.pictures[picture as usize];
        let half = Vec2::new(width, width * shape) / 2.0;
        let across = Vec2::new(half.x, -half.y);
        Piece { corners: [-half, across, half, -across], area }
    }

    pub fn image(&self) -> Image {
        let mut image = Image::new(
            Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
            TextureDimension::D2,
            self.pixels.clone(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        crate::textures::add_mipmaps(&mut image, crate::textures::TextureKind::Colors, LEVELS);
        image
    }

    fn draw() -> Self {
        let face = Face::parse(FONT, 0).expect("the game's own font can be read");
        let em = f32::from(face.units_per_em());
        let mut drawings = vec![
            picture_of_svg(include_bytes!("../../../assets/icons/cd_logo.svg"), 256),
            picture_of_png(include_bytes!("../../../assets/icons/cd_logo_striped.png")),
            picture_of_svg(include_bytes!("../../../assets/icons/cdc_logo_left.svg"), 256),
            picture_of_svg(include_bytes!("../../../assets/icons/cdc_logo_right.svg"), 256),
            picture_of_svg(include_bytes!("../../../assets/icons/db_logo.svg"), 256),
            picture_of_svg(include_bytes!("../../../assets/icons/vectron_cities.svg"), 2016),
            picture_of_svg(include_bytes!("../../../assets/icons/vectron_slogan.svg"), 880),
            picture_of_svg(include_bytes!("../../../assets/icons/vectron_map.svg"), 872),
            picture_of_svg(include_bytes!("../../../assets/icons/cd_logo_old.svg"), 232),
        ];
        let picture_count = drawings.len();
        let mut letters_drawn = Vec::new();
        for weight in Weight::ALL {
            for letter in letters(weight) {
                let (width, outline) = match (letter, face.glyph_index(letter)) {
                    ('←' | '→', _) => (ARROW_WIDTH, arrow(letter == '→')),
                    (_, Some(id)) => (f32::from(face.glyph_hor_advance(id).unwrap_or(0)) / em, outline(&face, id)),
                    _ => continue,
                };
                let advance = width + weight.extra() / 4.0;
                let ink = outline.and_then(|outline| draw_letter(&outline, weight)).map(|(drawing, low)| {
                    drawings.push(drawing);
                    (drawings.len() - 1, low)
                });
                letters_drawn.push(((letter, weight), advance, ink));
            }
        }
        let (areas, pixels) = Sheet::arrange(&drawings);
        let size = |i: usize| Vec2::new(drawings[i].width as f32, drawings[i].height as f32);
        let glyphs = letters_drawn.into_iter().map(|(letter, advance, ink)| {
            let ink = ink.map(|(i, low)| Ink { area: areas[i], low, high: low + size(i) / LETTER_SIZE });
            (letter, Glyph { ink, advance })
        });
        let glyphs = glyphs.collect();
        let pictures = (0..picture_count).map(|i| (areas[i], size(i).y / size(i).x)).collect();
        // A line reaches from the highest accents to the lowest tails.
        let below_middle = (f32::from(face.ascender()) + f32::from(face.descender())) / 2.0 / em;
        let line_height = f32::from(face.height() + face.line_gap()) / em;
        Self { glyphs, pictures, below_middle, line_height, pixels }
    }
}

/// Players may give stations any name, but what is written boldly is always the same.
fn letters(weight: Weight) -> Vec<char> {
    let ascii = ' '..='~';
    match weight {
        Weight::Usual => ascii.chain('\u{a0}'..='\u{17f}').chain("–—‘’‚“”„…⁷".chars()).collect(),
        _ => ascii.chain("ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽáčďéěíňóřšťúůýžąłżü–²³⁵⁷⁸⁰←→".chars()).collect(),
    }
}

struct Drawing {
    width: u32,
    height: u32,
    /// Red, green, blue and how solid it is.
    pixels: Vec<u8>,
}

/// Draws a picture whose colours are its own.
pub fn picture_in_colour(svg: &[u8], width: u32) -> Image {
    let drawn = draw_svg(svg, width);
    let colours = drawn.pixels().iter().map(|pixel| pixel.demultiply());
    Image::new(
        Extent3d { width: drawn.width(), height: drawn.height(), depth_or_array_layers: 1 },
        TextureDimension::D2,
        colours.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn picture_of_svg(svg: &[u8], width: u32) -> Drawing {
    white(&draw_svg(svg, width))
}

pub fn draw_svg(svg: &[u8], width: u32) -> Pixmap {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .expect("the game's own pictures can be read");
    let scale = width as f32 / tree.size().width();
    let mut pixels = Pixmap::new(width, (tree.size().height() * scale).round() as u32).expect("it has a size");
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixels.as_mut());
    pixels
}

fn picture_of_png(png: &[u8]) -> Drawing {
    let image = Image::from_buffer(
        png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::MAIN_WORLD,
    )
    .expect("the game's own pictures can be read");
    Drawing { width: image.width(), height: image.height(), pixels: image.data.expect("it was just read") }
}

/// These are all drawn in white, and get their colour from the model.
fn white(drawn: &Pixmap) -> Drawing {
    let solid = |pixel: &PremultipliedColorU8| [255, 255, 255, pixel.alpha()];
    Drawing { width: drawn.width(), height: drawn.height(), pixels: drawn.pixels().iter().flat_map(solid).collect() }
}

/// The outline of a letter whose size is 1.
fn outline(face: &Face, id: GlyphId) -> Option<Path> {
    struct Outline(PathBuilder);
    impl OutlineBuilder for Outline {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.move_to(x, y);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.line_to(x, y);
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            self.0.quad_to(x1, y1, x, y);
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            self.0.cubic_to(x1, y1, x2, y2, x, y);
        }
        fn close(&mut self) {
            self.0.close();
        }
    }
    let mut outline = Outline(PathBuilder::new());
    face.outline_glyph(id, &mut outline)?;
    let size = 1.0 / f32::from(face.units_per_em());
    outline.0.finish()?.transform(Transform::from_scale(size, size))
}

const ARROW_WIDTH: f32 = 1.0;

/// Wagons measure themselves with arrows, which the font lacks.
fn arrow(points_right: bool) -> Option<Path> {
    const MIDDLE: f32 = 0.36;
    let mut outline = PathBuilder::new();
    let corners = [(0.06, 0.03), (0.68, 0.03), (0.68, 0.17), (0.94, 0.0), (0.68, -0.17), (0.68, -0.03), (0.06, -0.03)];
    for (i, (along, up)) in corners.into_iter().enumerate() {
        let x = if points_right { along } else { ARROW_WIDTH - along };
        if i == 0 { outline.move_to(x, MIDDLE + up) } else { outline.line_to(x, MIDDLE + up) }
    }
    outline.close();
    outline.finish()
}

/// Also returns where its lower left corner is, seen from the start of the letter on its line.
fn draw_letter(path: &Path, weight: Weight) -> Option<(Drawing, Vec2)> {
    let scale = LETTER_SIZE;
    let extra = weight.extra() * LETTER_SIZE;
    // Thicker letters grow to the right and upwards only, so that they stand on the same line.
    let bounds = path.bounds();
    let low = Vec2::new((bounds.left() * scale).floor(), (bounds.top() * scale).floor()) - 1.0;
    let high = Vec2::new((bounds.right() * scale + extra).ceil(), (bounds.bottom() * scale + extra).ceil()) + 1.0;
    let mut pixels = Pixmap::new((high.x - low.x) as u32, (high.y - low.y) as u32)?;
    let place = Transform::from_row(scale, 0.0, 0.0, -scale, extra / 2.0 - low.x, high.y - extra / 2.0);
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color_rgba8(255, 255, 255, 255);
    pixels.fill_path(path, &paint, FillRule::Winding, place, None);
    if extra > 0.0 {
        let stroke = Stroke { width: extra / scale, line_join: LineJoin::Miter, ..Default::default() };
        pixels.stroke_path(path, &paint, &stroke, place, None);
    }
    Some((white(&pixels), low / LETTER_SIZE))
}

/// Drawings side by side in rows.
struct Sheet {
    pixels: Vec<u8>,
    x: u32,
    y: u32,
    row_height: u32,
}

impl Sheet {
    fn new() -> Self {
        // Nothing there, but white, as that shows at the edges of letters.
        let pixels = [255, 255, 255, 0].repeat((SIDE * SIDE) as usize);
        Self { pixels, x: MARGIN, y: MARGIN, row_height: 0 }
    }

    /// Where each drawing went, and the pixels of all. The highest come first, as that wastes the least room.
    fn arrange(drawings: &[Drawing]) -> (Vec<Area>, Vec<u8>) {
        let mut sheet = Self::new();
        let mut order: Vec<_> = (0..drawings.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(drawings[i].height));
        let mut areas = vec![Area { from: Vec2::ZERO, to: Vec2::ZERO }; drawings.len()];
        for i in order {
            areas[i] = sheet.add(&drawings[i]);
        }
        (areas, sheet.pixels)
    }

    fn add(&mut self, drawing: &Drawing) -> Area {
        if self.x + drawing.width + MARGIN > SIDE {
            (self.x, self.y) = (MARGIN, self.y + self.row_height + MARGIN);
            self.row_height = 0;
        }
        let (x, y) = (self.x, self.y);
        assert!(y + drawing.height + MARGIN <= SIDE, "there is room for all letters");
        let row = drawing.width as usize * 4;
        for (i, line) in drawing.pixels.chunks_exact(row).enumerate() {
            let at = ((y as usize + i) * SIDE as usize + x as usize) * 4;
            self.pixels[at..at + row].copy_from_slice(line);
        }
        self.x += drawing.width + MARGIN;
        self.row_height = self.row_height.max(drawing.height);
        let from = Vec2::new(x as f32, y as f32);
        let size = Vec2::new(drawing.width as f32, drawing.height as f32);
        Area { from: from / SIDE as f32, to: (from + size) / SIDE as f32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reach(pieces: &[Piece]) -> (Vec2, Vec2) {
        let corners = || pieces.iter().flat_map(|piece| piece.corners);
        (corners().fold(Vec2::INFINITY, Vec2::min), corners().fold(Vec2::NEG_INFINITY, Vec2::max))
    }

    #[test]
    fn lines_begin_where_they_should() {
        let text = "České dráhy";
        let (low, high) = reach(&atlas().text(text, 1.0, Style::USUAL));
        assert!((low.x + high.x).abs() < 0.1, "{low} to {high}");
        assert!(low.y > -0.75 && low.y < -0.4 && high.y > 0.35 && high.y < 0.8, "{low} to {high}");
        let (left, _) = reach(&atlas().text(text, 1.0, Style::USUAL.left()));
        assert!(left.x.abs() < 0.1, "{left}");
        let (_, right) = reach(&atlas().text(text, 1.0, Style::USUAL.right()));
        assert!(right.x.abs() < 0.1, "{right}");
        // A quarter as large.
        let (small_low, small_high) = reach(&atlas().text(text, 0.25, Style::USUAL));
        assert!(((small_high.x - small_low.x) * 4.0 - (high.x - low.x)).abs() < 0.01);
    }

    #[test]
    fn narrow_letters_stand_as_far_apart() {
        let narrow = atlas().text("EEE", 1.0, Style::narrow(0.5));
        let wide = atlas().text("EEE", 1.0, Style::narrow(1.0));
        let width = |piece: &Piece| piece.corners[1].x - piece.corners[0].x;
        let gap = |pieces: &[Piece]| pieces[1].corners[0].x - pieces[0].corners[0].x;
        assert!((width(&narrow[0]) * 2.0 - width(&wide[0])).abs() < 1e-3);
        assert!((gap(&narrow) - gap(&wide)).abs() < 1e-3);
    }

    #[test]
    fn lines_stand_below_each_other() {
        let pieces = atlas().text("E\nE", 1.0, Style::USUAL);
        let single = atlas().text("E", 1.0, Style::USUAL);
        let height = |piece: &Piece| piece.corners[0].y;
        assert!((height(&pieces[0]) + height(&pieces[1]) - 2.0 * height(&single[0])).abs() < 1e-3);
        assert!((height(&pieces[0]) - height(&pieces[1]) - 1.36).abs() < 0.01);
    }

    #[test]
    fn every_letter_is_there() {
        let count = |text: &str, style| atlas().text(text, 1.0, style).len();
        assert_eq!(count("Žďár nad Sázavou", Style::USUAL), 14);
        assert_eq!(count("CZ-ČD 95 54 5 810 477-0", Style::narrow(0.8)), 18);
        assert_eq!(count("|← 9,00 m →|", Style::narrow(0.8)), 9);
        assert_eq!(count("Btax⁷⁸⁰ 11–78", Style::narrow(0.8)), 12);
        // What the font lacks is not passed over in silence.
        assert_eq!(count("日", Style::USUAL), 1);
    }

    #[test]
    fn pictures_keep_their_shape() {
        let piece = atlas().picture(Picture::CargoLeft, 2.0);
        assert!((piece.corners[2] - Vec2::new(1.0, 0.84)).length() < 1e-3);
        let piece = atlas().picture(Picture::CeskeDrahyStriped, 2.56);
        assert!((piece.corners[2] - Vec2::new(1.28, 0.82)).length() < 1e-3);
    }
}
