use std::sync::Arc;

use gpui::{Image, ImageFormat};

const LIGHT_LOGO: &[u8] = include_bytes!("../../assets/branding/primeframe-light-symbol.png");
const DEEP_LOGO: &[u8] = include_bytes!("../../assets/branding/primeframe-deep-symbol.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LogoVariant {
    Light,
    Deep,
}

pub(super) struct LogoAssets {
    light: Arc<Image>,
    deep: Arc<Image>,
}

impl LogoAssets {
    pub fn new() -> Self {
        Self {
            light: load_logo(LIGHT_LOGO),
            deep: load_logo(DEEP_LOGO),
        }
    }

    pub fn image(&self, variant: LogoVariant) -> Arc<Image> {
        match variant {
            LogoVariant::Light => self.light.clone(),
            LogoVariant::Deep => self.deep.clone(),
        }
    }
}

fn load_logo(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_logos_are_distinct_visible_images_with_transparent_backgrounds() {
        let logos = LogoAssets::new();
        let light = logos.image(LogoVariant::Light);
        let deep = logos.image(LogoVariant::Deep);
        assert_ne!(light.id(), deep.id());

        for logo in [light, deep] {
            let image = image::load_from_memory(&logo.bytes).unwrap().to_rgba8();
            assert_eq!(image.dimensions(), (1024, 1024));
            assert_eq!(image.get_pixel(0, 0).0[3], 0);
            assert!(image.pixels().any(|pixel| pixel.0[3] > 0));
        }
    }
}
