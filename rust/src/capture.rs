//! Port de utils/capture.py: monitor primario -> PNG -> base64, y pista de tema.
use base64::Engine;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbImage};

pub fn grab() -> Result<RgbImage, String> {
    // xcap puede entrar en pánico en compositores Wayland sin protocolo de captura (p. ej. WSLg).
    std::panic::catch_unwind(grab_inner).unwrap_or_else(|_| Err("este escritorio no permite capturar la pantalla".into()))
}

fn grab_inner() -> Result<RgbImage, String> {
    let mons = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let mon = mons.iter().find(|m| m.is_primary().unwrap_or(false)).or(mons.first()).ok_or("No hay monitores")?;
    let rgba = mon.capture_image().map_err(|e| e.to_string())?;
    let (w, h) = rgba.dimensions();
    // RGB como en Python (Image.frombytes "RGB"): 25 % menos datos que RGBA para el PNG.
    let rgb: Vec<u8> = rgba.into_raw().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    Ok(RgbImage::from_raw(w, h, rgb).unwrap())
}

pub fn png(img: &RgbImage) -> Vec<u8> {
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Default, PngFilter::Adaptive)
        .write_image(img.as_raw(), img.width(), img.height(), ExtendedColorType::Rgb8)
        .expect("codificar PNG en memoria");
    out
}

pub fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// 'light' o 'dark' según el 20 % inferior, igual que get_theme_hint_from_image
/// (PIL .resize((1,1)) usa bicúbico por defecto -> CatmullRom).
pub fn theme(img: &RgbImage) -> &'static str {
    let (w, h) = img.dimensions();
    let y0 = (h as f64 * 0.8) as u32;
    let strip = imageops::crop_imm(img, 0, y0, w, h - y0);
    let px = imageops::resize(&*strip, 1, 1, FilterType::CatmullRom);
    let [r, g, b] = px.get_pixel(0, 0).0.map(f64::from);
    if 0.299 * r + 0.587 * g + 0.114 * b > 127.5 { "light" } else { "dark" }
}

#[cfg(test)]
mod tests {
    #[test]
    fn theme_light_dark() {
        let white = image::RgbImage::from_pixel(100, 100, image::Rgb([250, 250, 250]));
        let black = image::RgbImage::from_pixel(100, 100, image::Rgb([5, 5, 5]));
        assert_eq!(super::theme(&white), "light");
        assert_eq!(super::theme(&black), "dark");
        let png = super::png(&white);
        assert_eq!(&png[1..4], b"PNG");
    }
}
