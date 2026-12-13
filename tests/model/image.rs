// SPDX-License-Identifier: AGPL-3.0-only

use super::image;

#[test]
fn prepares_image_without_cropping_or_448_resize() -> anyhow::Result<()> {
    let original = ::image::RgbImage::from_pixel(29, 55, ::image::Rgb([255, 0, 0]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    ::image::DynamicImage::ImageRgb8(original).write_to(&mut bytes, ::image::ImageFormat::Png)?;
    let prepared = image::load_bytes(bytes.get_ref(), ::image::ImageFormat::Png)?;
    assert_eq!((prepared.width, prepared.height), (56, 56));
    assert_eq!(prepared.pixels.len(), 3 * 56 * 56);
    assert!(prepared.pixels.iter().all(|value| value.is_finite()));
    Ok(())
}

#[test]
fn resizes_large_images_without_stretching_or_cropping() -> anyhow::Result<()> {
    for (width, height, canvas, content) in [
        (1600, 800, (672, 336), (672, 336)),
        (800, 1600, (336, 672), (336, 672)),
        (1600, 1600, (672, 672), (672, 672)),
        (29, 55, (56, 56), (29, 55)),
        (10_000, 1, (672, 28), (672, 1)),
    ] {
        let original = ::image::RgbImage::from_pixel(width, height, ::image::Rgb([255, 0, 0]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        ::image::DynamicImage::ImageRgb8(original)
            .write_to(&mut bytes, ::image::ImageFormat::Png)?;
        let prepared = image::load_bytes(bytes.get_ref(), ::image::ImageFormat::Png)?;

        assert_eq!((prepared.width, prepared.height), canvas);
        assert!(prepared.width <= 672 && prepared.height <= 672);
        assert!(prepared.pixels.iter().all(|value| value.is_finite()));
        let plane = prepared.width * prepared.height;
        let content_pixels = prepared.pixels[..plane]
            .iter()
            .filter(|value| **value > 0.0)
            .count();
        assert_eq!(content_pixels, content.0 * content.1);
    }

    Ok(())
}

#[test]
fn reports_decoding_errors_for_recognized_images() {
    let bytes = b"\x89PNG\r\n\x1A\n";
    let format = crate::indexer::sniff_image(bytes).unwrap();
    let error = image::load_bytes(bytes, format).err().unwrap();
    assert_eq!(error.to_string(), "decoding image");
}
