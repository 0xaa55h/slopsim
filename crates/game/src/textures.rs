//! Reads pictures and makes the smaller copies of them that are used from far away.

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType,
};
use glam::Vec3;

const ANISOTROPY: u16 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureKind {
    Colors,
    /// Which way a surface faces, for its finest details.
    Normals,
}

/// A picture that repeats in both directions.
pub fn load(png: &[u8], kind: TextureKind) -> Image {
    let mut image = Image::from_buffer(
        png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        kind == TextureKind::Colors,
        ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        }),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the game's own pictures can be read");
    add_mipmaps(&mut image, kind, u32::MAX);
    image
}

/// Adds copies of half the size, and half of that, down to a single pixel or until there are so many.
pub fn add_mipmaps(image: &mut Image, kind: TextureKind, most: u32) {
    let (mut width, mut height) = (image.width() as usize, image.height() as usize);
    let data = image.data.as_mut().expect("the picture was just read");
    assert_eq!(data.len(), width * height * 4, "four bytes for every pixel");
    let (mut from, mut levels) = (0, 1);
    while levels < most && (width > 1 || height > 1) {
        let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
        let next = data.len();
        for y in 0..half_height {
            for x in 0..half_width {
                let pixels = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                    let at = from + ((y * 2 + dy).min(height - 1) * width + (x * 2 + dx).min(width - 1)) * 4;
                    [data[at], data[at + 1], data[at + 2], data[at + 3]]
                });
                data.extend(match kind {
                    TextureKind::Colors => mean(pixels),
                    TextureKind::Normals => mean_normal(pixels),
                });
            }
        }
        (from, width, height) = (next, half_width, half_height);
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
}

fn mean(pixels: [[u8; 4]; 4]) -> [u8; 4] {
    std::array::from_fn(|i| ((pixels.iter().map(|p| u32::from(p[i])).sum::<u32>() + 2) / 4) as u8)
}

fn mean_normal(pixels: [[u8; 4]; 4]) -> [u8; 4] {
    let sum: Vec3 = pixels.iter().map(|p| Vec3::new(p[0].into(), p[1].into(), p[2].into()) / 127.5 - 1.0).sum();
    let bytes = ((sum.normalize_or(Vec3::Z) + 1.0) * 127.5).round();
    [bytes.x as u8, bytes.y as u8, bytes.z as u8, 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_copies_reach_a_single_pixel() {
        let image = load(include_bytes!("../../../assets/textures/sleeper_wood.png"), TextureKind::Colors);
        assert_eq!((image.width(), image.height()), (512, 128));
        assert_eq!(image.texture_descriptor.mip_level_count, 10);
        let pixels: usize = (0..10).map(|level| (512usize >> level).max(1) * (128usize >> level).max(1)).sum();
        assert_eq!(image.data.unwrap().len(), pixels * 4);
    }

    #[test]
    fn averages_keep_colours_and_directions() {
        assert_eq!(
            mean([[10, 0, 255, 255], [20, 0, 255, 255], [30, 0, 255, 255], [40, 2, 255, 255]]),
            [25, 1, 255, 255]
        );
        let tilted = [[255, 128, 128, 255], [0, 128, 128, 255], [128, 128, 255, 255], [128, 128, 255, 255]];
        let [x, y, z, _] = mean_normal(tilted);
        assert!(x.abs_diff(128) <= 1 && y.abs_diff(128) <= 1 && z >= 254, "{x} {y} {z}");
    }
}
