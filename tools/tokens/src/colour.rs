//! Colour maths (feature 009 T012): sRGB, WCAG 2.x contrast, Oklab/OKLCH, lightness shifts.
//!
//! All colours are `[u8; 3]` sRGB. OKLCH uses the standard Oklab matrices (Björn Ottosson).

/// An sRGB colour, 8 bits per channel.
pub type Rgb = [u8; 3];

/// Parses `#RRGGBB` (either case). Anything else is `None`.
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let b = s.as_bytes();
    if b.len() != 7 || b[0] != b'#' || !s.is_ascii() {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([ch(1)?, ch(3)?, ch(5)?])
}

/// Formats as `#RRGGBB` (uppercase), the form the schema requires.
pub fn to_hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// sRGB channel (0..=255) to linear light (0..=1).
pub fn srgb_to_linear(v: u8) -> f64 {
    let c = f64::from(v) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Linear light to an sRGB fraction, clamped to 0..=1.
pub fn linear_to_srgb(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

/// WCAG 2.x relative luminance.
pub fn luminance(c: Rgb) -> f64 {
    0.2126 * srgb_to_linear(c[0]) + 0.7152 * srgb_to_linear(c[1]) + 0.0722 * srgb_to_linear(c[2])
}

/// WCAG 2.x contrast ratio, 1.0..=21.0, symmetric.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Contrast of two `#RRGGBB` strings; `None` when either is malformed.
pub fn contrast_hex(a: &str, b: &str) -> Option<f64> {
    Some(contrast(parse_hex(a)?, parse_hex(b)?))
}

/// CSS `color-mix(in srgb, a <share>, b)` for two `#RRGGBB` strings.
pub fn mix_hex(a: &str, b: &str, share: f64) -> Option<String> {
    let (a, b) = (parse_hex(a)?, parse_hex(b)?);
    let ch = |i: usize| (f64::from(a[i]) * share + f64::from(b[i]) * (1.0 - share)).round() as u8;
    Some(to_hex([ch(0), ch(1), ch(2)]))
}

/// A colour in OKLCH: perceptual lightness `l` (0..1), chroma `c`, hue `h` in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

/// sRGB to Oklab `(L, a, b)`.
pub fn rgb_to_oklab(c: Rgb) -> (f64, f64, f64) {
    let (r, g, b) = (srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    (
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    )
}

/// Oklab to linear sRGB, not clamped (values outside 0..=1 are out of gamut).
pub fn oklab_to_linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
        -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
        -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3,
    ]
}

/// sRGB to OKLCH.
pub fn rgb_to_oklch(c: Rgb) -> Oklch {
    let (l, a, b) = rgb_to_oklab(c);
    Oklch { l, c: a.hypot(b), h: b.atan2(a) }
}

/// Chroma is multiplied by this until the colour is inside the sRGB gamut.
pub const GAMUT_CHROMA_FACTOR: f64 = 0.95;

/// Matrix rounding puts pure-edge colours (a channel of exactly 0 or 255) a hair outside 0..=1;
/// anything that rounds to a valid 8-bit channel counts as inside the gamut.
const GAMUT_EPS: f64 = 1e-4;

fn in_gamut(rgb: [f64; 3]) -> bool {
    rgb.iter().all(|&x| (-GAMUT_EPS..=1.0 + GAMUT_EPS).contains(&x))
}

/// OKLCH to sRGB. An out-of-gamut colour keeps its lightness and hue and loses chroma
/// (multiplied by [`GAMUT_CHROMA_FACTOR`] until it fits), then each channel is rounded.
pub fn oklch_to_rgb(k: Oklch) -> Rgb {
    let mut chroma = k.c;
    let lin = loop {
        let lin = oklab_to_linear(k.l, chroma * k.h.cos(), chroma * k.h.sin());
        if in_gamut(lin) || chroma < 1e-6 {
            break lin;
        }
        chroma *= GAMUT_CHROMA_FACTOR;
    };
    let q = |x: f64| (linear_to_srgb(x) * 255.0).round() as u8;
    [q(lin[0]), q(lin[1]), q(lin[2])]
}

/// Same hue and chroma, lightness set to `l` (gamut-mapped).
pub fn with_lightness(c: Rgb, l: f64) -> Rgb {
    let k = rgb_to_oklch(c);
    oklch_to_rgb(Oklch { l, ..k })
}

/// `fg` at opacity `alpha` over `bg`, blended per channel in sRGB.
pub fn blend(fg: Rgb, bg: Rgb, alpha: f64) -> Rgb {
    let mix = |f: u8, b: u8| (alpha * f64::from(f) + (1.0 - alpha) * f64::from(b)).round() as u8;
    [mix(fg[0], bg[0]), mix(fg[1], bg[1]), mix(fg[2], bg[2])]
}
