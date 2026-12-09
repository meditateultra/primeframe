use std::{fs::File, io::BufReader, path::Path};

use anyhow::{Context, Result, anyhow, bail};
use image::{RgbImage, imageops::FilterType};
use jpeg_decoder::{CodingProcess, Decoder, PixelFormat};

// Bound unusually large/progressive JPEG decode buffers as well as cached rasters.
const MAX_DECODE_BYTES: usize = 96 * 1024 * 1024;

pub fn jpeg_dimensions(path: &Path) -> Result<(u32, u32)> {
    let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
    decoder.read_info()?;
    let info = decoder.info().ok_or_else(|| anyhow!("JPEG 缺少尺寸信息"))?;
    Ok((u32::from(info.width), u32::from(info.height)))
}

pub fn decode_scaled(path: &Path, max_edge: u32) -> Result<RgbImage> {
    if max_edge == 0 || max_edge > u16::MAX as u32 {
        bail!("缩略图尺寸无效");
    }
    let file = File::open(path).with_context(|| format!("无法读取 {}", path.display()))?;
    let mut decoder = Decoder::new(BufReader::new(file));
    decoder.set_max_decoding_buffer_size(MAX_DECODE_BYTES);
    decoder
        .read_info()
        .with_context(|| format!("无法解码 {}", path.display()))?;
    let info = decoder.info().ok_or_else(|| anyhow!("JPEG 缺少尺寸信息"))?;
    // Progressive JPEGs keep full-resolution DCT coefficients even with scaled IDCT.
    // Reject extreme inputs before the decoder allocates those coefficients.
    let padded_pixels =
        u64::from(info.width).div_ceil(16) * 16 * (u64::from(info.height).div_ceil(16) * 16);
    if info.coding_process == CodingProcess::DctProgressive
        && padded_pixels * info.pixel_format.pixel_bytes() as u64 * 2 > 256 * 1024 * 1024
    {
        bail!("渐进式 JPEG 超出解码内存上限：{}", path.display());
    }
    let (width, height) = fit_dimensions(u32::from(info.width), u32::from(info.height), max_edge);
    // JPEG IDCT supports 1/2, 1/4, and 1/8 decoding before allocating RGB pixels.
    decoder.scale(width as u16, height as u16)?;
    let scaled = decoder.info().ok_or_else(|| anyhow!("JPEG 缺少尺寸信息"))?;
    if u64::from(scaled.width) * u64::from(scaled.height) * scaled.pixel_format.pixel_bytes() as u64
        > MAX_DECODE_BYTES as u64
    {
        bail!("JPEG 超出解码内存上限：{}", path.display());
    }
    let pixels = decoder
        .decode()
        .with_context(|| format!("无法解码 {}", path.display()))?;
    let info = decoder.info().ok_or_else(|| anyhow!("JPEG 缺少尺寸信息"))?;
    let rgb = match info.pixel_format {
        PixelFormat::RGB24 => pixels,
        PixelFormat::L8 => pixels.into_iter().flat_map(|value| [value; 3]).collect(),
        PixelFormat::L16 => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|bytes| {
                let value = (u16::from_ne_bytes([bytes[0], bytes[1]]) / 257) as u8;
                [value; 3]
            })
            .collect(),
        PixelFormat::CMYK32 => pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| {
                let channel = |value: u8| {
                    ((255 - u16::from(value)) * (255 - u16::from(pixel[3])) / 255) as u8
                };
                [channel(pixel[0]), channel(pixel[1]), channel(pixel[2])]
            })
            .collect(),
    };
    let image = RgbImage::from_raw(u32::from(info.width), u32::from(info.height), rgb)
        .ok_or_else(|| anyhow!("JPEG 像素数据无效"))?;
    if image.width() <= max_edge && image.height() <= max_edge {
        Ok(image)
    } else {
        let (width, height) = fit_dimensions(image.width(), image.height(), max_edge);
        Ok(image::imageops::resize(
            &image,
            width,
            height,
            FilterType::Triangle,
        ))
    }
}

fn fit_dimensions(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    let longest = width.max(height).max(1);
    if longest <= max_edge {
        return (width.max(1), height.max(1));
    }
    (
        (u64::from(width) * u64::from(max_edge) / u64::from(longest)).max(1) as u32,
        (u64::from(height) * u64::from(max_edge) / u64::from(longest)).max(1) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_landscape_and_portrait_decode_to_bounded_rasters() {
        let directory = tempfile::tempdir().unwrap();
        for (width, height) in [(6000, 4000), (4000, 6000)] {
            let path = directory.path().join("large.jpg");
            RgbImage::from_pixel(width, height, image::Rgb([40, 120, 200]))
                .save(&path)
                .unwrap();
            let thumbnail = decode_scaled(&path, 512).unwrap();
            assert_eq!(thumbnail.dimensions(), fit_dimensions(width, height, 512));
            assert!(thumbnail.as_raw().len() <= 512 * 512 * 3);
            let pixel = thumbnail.get_pixel(100, 100);
            assert!((i16::from(pixel[0]) - 40).abs() <= 3);
            assert!((i16::from(pixel[2]) - 200).abs() <= 3);
        }
    }

    #[test]
    fn small_images_keep_their_size_and_broken_images_fail() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("small.jpg");
        RgbImage::from_pixel(120, 80, image::Rgb([20, 30, 40]))
            .save(&path)
            .unwrap();
        assert_eq!(decode_scaled(&path, 512).unwrap().dimensions(), (120, 80));
        std::fs::write(&path, b"broken").unwrap();
        assert!(decode_scaled(&path, 512).is_err());
        assert!(decode_scaled(&path, 0).is_err());
    }

    #[test]
    fn dimensions_only_need_the_header_and_do_not_read_image_pixels() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("header.jpg");
        RgbImage::from_pixel(320, 240, image::Rgb([20, 30, 40]))
            .save(&path)
            .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let start = bytes
            .windows(2)
            .position(|marker| marker == [0xff, 0xc0])
            .unwrap();
        let length = usize::from(u16::from_be_bytes([bytes[start + 2], bytes[start + 3]]));
        std::fs::write(&path, &bytes[..start + 2 + length]).unwrap();
        assert_eq!(jpeg_dimensions(&path).unwrap(), (320, 240));
        assert!(decode_scaled(&path, 512).is_err());
    }
}
