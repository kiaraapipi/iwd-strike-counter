use crate::core::{Badge, BADGES};
use eframe::egui::{self, ColorImage, TextureHandle};
use image::ImageFormat;

const PNG64: [&[u8]; 19] = [
    include_bytes!("../assets/visuals/x64/iWD_01_0000500_Pince.png"),
    include_bytes!("../assets/visuals/x64/iWD_02_0001000_Mitaines.png"),
    include_bytes!("../assets/visuals/x64/iWD_03_0002000_Bottes.png"),
    include_bytes!("../assets/visuals/x64/iWD_04_0003000_Beret.png"),
    include_bytes!("../assets/visuals/x64/iWD_05_0004000_Gilet.png"),
    include_bytes!("../assets/visuals/x64/iWD_06_0005000_Stabba_PIG.png"),
    include_bytes!("../assets/visuals/x64/iWD_07_0010000_Gladius.png"),
    include_bytes!("../assets/visuals/x64/iWD_08_0015000_FAMAS.png"),
    include_bytes!("../assets/visuals/x64/iWD_09_0020000_Counterspell.png"),
    include_bytes!("../assets/visuals/x64/iWD_10_0030000_Blason.png"),
    include_bytes!("../assets/visuals/x64/iWD_11_0040000_Delicia.png"),
    include_bytes!("../assets/visuals/x64/iWD_12_0050000_Hyoe.png"),
    include_bytes!("../assets/visuals/x64/iWD_13_0100000_Marace.png"),
    include_bytes!("../assets/visuals/x64/iWD_14_0200000_Ordo.png"),
    include_bytes!("../assets/visuals/x64/iWD_15_0300000_Gerbi.png"),
    include_bytes!("../assets/visuals/x64/iWD_16_0400000_Evilsmile.png"),
    include_bytes!("../assets/visuals/x64/iWD_17_0500000_Zukkun.png"),
    include_bytes!("../assets/visuals/x64/iWD_18_0750000_Nyarace.png"),
    include_bytes!("../assets/visuals/x64/iWD_19_1000000_iWD_Transcendance.png"),
];

const PNG128: [&[u8]; 19] = [
    include_bytes!("../assets/visuals/x128/iWD_01_0000500_Pince.png"),
    include_bytes!("../assets/visuals/x128/iWD_02_0001000_Mitaines.png"),
    include_bytes!("../assets/visuals/x128/iWD_03_0002000_Bottes.png"),
    include_bytes!("../assets/visuals/x128/iWD_04_0003000_Beret.png"),
    include_bytes!("../assets/visuals/x128/iWD_05_0004000_Gilet.png"),
    include_bytes!("../assets/visuals/x128/iWD_06_0005000_Stabba_PIG.png"),
    include_bytes!("../assets/visuals/x128/iWD_07_0010000_Gladius.png"),
    include_bytes!("../assets/visuals/x128/iWD_08_0015000_FAMAS.png"),
    include_bytes!("../assets/visuals/x128/iWD_09_0020000_Counterspell.png"),
    include_bytes!("../assets/visuals/x128/iWD_10_0030000_Blason.png"),
    include_bytes!("../assets/visuals/x128/iWD_11_0040000_Delicia.png"),
    include_bytes!("../assets/visuals/x128/iWD_12_0050000_Hyoe.png"),
    include_bytes!("../assets/visuals/x128/iWD_13_0100000_Marace.png"),
    include_bytes!("../assets/visuals/x128/iWD_14_0200000_Ordo.png"),
    include_bytes!("../assets/visuals/x128/iWD_15_0300000_Gerbi.png"),
    include_bytes!("../assets/visuals/x128/iWD_16_0400000_Evilsmile.png"),
    include_bytes!("../assets/visuals/x128/iWD_17_0500000_Zukkun.png"),
    include_bytes!("../assets/visuals/x128/iWD_18_0750000_Nyarace.png"),
    include_bytes!("../assets/visuals/x128/iWD_19_1000000_iWD_Transcendance.png"),
];

pub struct BadgeTextures {
    x64: Vec<TextureHandle>,
    x128: Vec<TextureHandle>,
}

impl BadgeTextures {
    pub fn new(ctx: &egui::Context) -> Result<Self, String> {
        let mut x64 = Vec::with_capacity(BADGES.len());
        let mut x128 = Vec::with_capacity(BADGES.len());
        for (index, badge) in BADGES.iter().enumerate() {
            x64.push(load_texture(ctx, badge, PNG64[index], 64)?);
            x128.push(load_texture(ctx, badge, PNG128[index], 128)?);
        }
        Ok(Self { x64, x128 })
    }

    pub fn get(&self, index: usize, compact: bool) -> &TextureHandle {
        let textures = if compact { &self.x64 } else { &self.x128 };
        &textures[index]
    }

    /// Accès explicite pour la grille Inventaire, sans réencoder les PNG.
    pub fn x64(&self, index: usize) -> Option<&TextureHandle> {
        self.x64.get(index)
    }

    /// Accès explicite pour le détail et le badge courant Normal.
    pub fn x128(&self, index: usize) -> Option<&TextureHandle> {
        self.x128.get(index)
    }
}

fn load_texture(
    ctx: &egui::Context,
    badge: &Badge,
    bytes: &[u8],
    expected_size: u32,
) -> Result<TextureHandle, String> {
    let image = decode_png(bytes, expected_size, badge.name)?;
    Ok(ctx.load_texture(
        format!(
            "iwd-badge-{}-x{}-{}",
            badge.rank, expected_size, badge.filename
        ),
        image,
        Default::default(),
    ))
}

fn decode_png(bytes: &[u8], expected_size: u32, label: &str) -> Result<ColorImage, String> {
    let image = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|error| format!("Badge {label} illisible : {error}"))?
        .to_rgba8();
    if image.width() != expected_size || image.height() != expected_size {
        return Err(format!(
            "Badge {label} en {} × {} au lieu de {expected_size} × {expected_size}",
            image.width(),
            image.height()
        ));
    }
    Ok(ColorImage::from_rgba_unmultiplied(
        [expected_size as usize, expected_size as usize],
        image.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_embedded_pngs_decode_at_their_exact_sizes() {
        assert_eq!(PNG64.len(), BADGES.len());
        assert_eq!(PNG128.len(), BADGES.len());
        for (index, badge) in BADGES.iter().enumerate() {
            for (bytes, expected_size) in [(PNG64[index], 64), (PNG128[index], 128)] {
                let image = decode_png(bytes, expected_size, badge.name).unwrap();
                assert_eq!(image.size, [expected_size as usize, expected_size as usize]);
                assert!(!image.pixels.is_empty());
            }
        }
    }

    #[test]
    fn invalid_png_is_reported() {
        assert!(decode_png(b"not a png", 64, "test").is_err());
    }
}
