//! Icons and pictures of vehicles for the interface.

use crate::lettering::draw_svg;
use crate::textures::{TextureKind, add_mipmaps};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_egui::egui::TextureId;
use bevy_egui::{EguiTextureHandle, EguiUserTextures};
use sim::trains::Car;
use std::collections::HashMap;

/// Icons are drawn larger than shown, to stay sharp on big screens.
const ICON_SIZE: u32 = 96;

macro_rules! icons {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../../../../assets/icons/", $name, ".svg")).as_slice())),*]
    };
}

macro_rules! vehicles {
    ($($name:literal)*) => {
        [$((
            $name,
            include_bytes!(concat!("../../../../assets/icons/vehicles/", $name, "_left.png")).as_slice(),
            include_bytes!(concat!("../../../../assets/icons/vehicles/", $name, "_right.png")).as_slice(),
        )),*]
    };
}

const ICONS: [(&str, &[u8]); 44] = icons! {
    "building" "close" "crossover" "crosswalk" "down" "etcs_block" "etcs_location" "etcs_stop" "fast" "fastest" "fleet"
    "graph" "grid" "ground" "lay" "look" "menu" "occupy" "pause" "platform" "play" "refit" "remove" "route" "save" "scenery" "signal" "signal_block"
    "signal_distant" "signal_entry" "signal_exit" "signal_repeater" "signal_route" "signal_shunting" "speed_board"
    "speed_warning" "stations" "timetables" "train" "tree" "tunnel" "uncouple" "undo" "up"
};

const VEHICLES: [(&str, &[u8], &[u8]); 42] = vehicles! {
    "010_cd" "014_cd" "111_cdc" "163_cd" "163_green" "193_cd" "193_db" "210_cdc" "210_red" "362_cd" "362_original"
    "362_regiojet" "383_cdc" "384_cd" "388_cdc" "388_regiojet" "7427_cdc" "742_red" "754_cd" "754_white" "810_cd" "8142_cd" "8142_rear_cd" "814_cd"
    "914_cd" "afmpz_cd" "avmz_regiojet" "bdmpee_cd" "bmee_green" "bmpz_cd" "bpee_cd" "bpmz_regiojet" "eas_cdc" "eas_cdc_loaded" "habbillns_cd" "habbillns_cd_loaded" "rmms_elzel" "rmms_elzel_loaded" "sgnss_cdc" "sgnss_cdc_loaded" "zacns_cdc" "zacns_cdc_loaded"
};

#[derive(Resource)]
pub struct Pictures {
    icons: HashMap<&'static str, TextureId>,
    /// Facing left and facing right.
    vehicles: HashMap<&'static str, [TextureId; 2]>,
}

impl Pictures {
    pub fn icon(&self, name: &str) -> TextureId {
        self.icons[name]
    }

    /// A vehicle from the side. Its front is on the left, or on the right if it is turned.
    pub fn vehicle(&self, car: &Car) -> TextureId {
        self.vehicles[car.picture().as_str()][usize::from(car.is_turned)]
    }
}

pub fn load(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut textures: ResMut<EguiUserTextures>) {
    let mut add = |image| textures.add_image(EguiTextureHandle::Strong(images.add(image)));
    let icons = ICONS.into_iter().map(|(name, svg)| (name, add(icon_of(svg)))).collect();
    let vehicles = VEHICLES.into_iter().map(|(name, left, right)| (name, [left, right].map(|png| add(photo_of(png)))));
    let vehicles = vehicles.collect();
    commands.insert_resource(Pictures { icons, vehicles });
}

fn icon_of(svg: &[u8]) -> Image {
    let drawn = draw_svg(svg, ICON_SIZE);
    finish(drawn.width(), drawn.height(), drawn.data().to_vec(), u32::MAX)
}

fn photo_of(png: &[u8]) -> Image {
    let image = Image::from_buffer(
        png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::MAIN_WORLD,
    )
    .expect("the game's own pictures can be read");
    let (width, height) = (image.width(), image.height());
    let mut pixels = image.data.expect("it was just read");
    // The interface wants colours that are darker where they let more through.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for part in &mut pixel[..3] {
            *part = ((u32::from(*part) * alpha + 127) / 255) as u8;
        }
    }
    // Smaller copies would make them look out of focus.
    finish(width, height, pixels, 1)
}

fn finish(width: u32, height: u32, pixels: Vec<u8>, copies: u32) -> Image {
    let size = Extent3d { width, height, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut image = Image::new(size, TextureDimension::D2, pixels, format, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    add_mipmaps(&mut image, TextureKind::Colors, copies);
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::mode::every_tool;
    use crate::ui::strip;
    use sim::trains::every_vehicle;

    #[test]
    fn everything_has_a_picture() {
        for car in every_vehicle().flat_map(|vehicle| [Car::new(vehicle), Car::loaded(vehicle)]) {
            assert!(VEHICLES.iter().any(|(name, ..)| *name == car.picture()), "{}", car.picture());
        }
        let icons = every_tool().map(|tool| tool.icon).chain(strip::icons());
        for icon in icons.filter(|icon| !icon.is_empty()) {
            assert!(ICONS.iter().any(|(name, _)| *name == icon), "{icon}");
        }
    }

    #[test]
    fn pictures_can_be_read() {
        ICONS.iter().for_each(|(_, svg)| assert_eq!(icon_of(svg).width(), ICON_SIZE));
        for (name, left, right) in VEHICLES {
            assert_eq!(photo_of(left).size(), photo_of(right).size(), "{name}");
        }
    }
}
