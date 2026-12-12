//! Brand asset generator (feature 009 T076, research R10, contracts/brand-assets.md).
//!
//! Everything is derived from `brand/source/` (the master icon and the two lockups) and
//! `design/catalog.json` (the palettes). `generate` builds every output in memory; `write` puts
//! the changed ones on disk (so a second run changes nothing); `stale` lists the files whose
//! committed bytes differ from a fresh build (the `check` subcommand, run in CI).
//!
//! Outputs: `brand/export/` (inventory items 1-16), `android/app/src/main/res/` (adaptive icon),
//! `static/` (web manifest, favicons and the manifest icons).

use std::path::Path;

use resvg::{tiny_skia, usvg};

/// Manbitna's uncoloured ink.
pub const INK: &str = "#121417";
/// White, only on ink or dark backgrounds.
pub const WHITE: &str = "#FFFFFF";

/// Sizes of `mark-<size>.png` (inventory item 2).
pub const MARK_SIZES: [u32; 5] = [24, 48, 96, 192, 512];

/// The Arabic wordmark, with vowel marks (the lockup sources carry the same text).
pub const NAME_AR: &str = "مَنبِتنا";

/// One generated file: a path relative to the repository root and its bytes.
pub type Output = (String, Vec<u8>);

/// A palette of the catalog: the colours a school mark uses (`main` for the book, `second` for
/// the page lines; the light values, since exports sit on light documents).
#[derive(Clone, Debug)]
pub struct Palette {
    pub id: String,
    pub main: String,
    pub second: String,
}

/// The palettes of `design/catalog.json`.
pub fn palettes(root: &Path) -> Result<Vec<Palette>, String> {
    let text = read(root, "design/catalog.json")?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("catalog.json: {e}"))?;
    let list = json["palettes"].as_array().ok_or("catalog.json: no palettes")?;
    list.iter()
        .map(|p| {
            let get = |k: &str| {
                p["light"][k]
                    .as_str()
                    .map(str::to_string)
                    .ok_or(format!("catalog.json: palette without light.{k}"))
            };
            Ok(Palette {
                id: p["id"].as_str().ok_or("catalog.json: palette without id")?.to_string(),
                main: get("main")?,
                second: get("second")?,
            })
        })
        .collect()
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

/// The `d` attribute of the element with the given id.
pub fn path_d(svg: &str, id: &str) -> Result<String, String> {
    let at = svg.find(&format!("id=\"{id}\"")).ok_or(format!("no element with id {id}"))?;
    let rest = &svg[at..];
    let d = rest.find(" d=\"").ok_or(format!("element {id} has no path data"))? + 4;
    let end = rest[d..].find('"').ok_or("unterminated attribute")?;
    Ok(rest[d..d + end].to_string())
}

/// Sets the fill of the element with the given id (its source fill is the ink).
fn set_fill(svg: &str, id: &str, colour: &str) -> Result<String, String> {
    let at = svg.find(&format!("id=\"{id}\"")).ok_or(format!("no element with id {id}"))?;
    let tag_end = at + svg[at..].find('>').ok_or("unterminated tag")?;
    let tag = &svg[at..tag_end];
    let needle = format!("fill=\"{INK}\"");
    if !tag.contains(&needle) {
        return Err(format!("element {id} does not start in the ink"));
    }
    let tag = tag.replacen(&needle, &format!("fill=\"{colour}\""), 1);
    Ok(format!("{}{}{}", &svg[..at], tag, &svg[tag_end..]))
}

fn recolour(svg: &str, book: &str, pages: &str, word: Option<&str>) -> Result<String, String> {
    let mut out = set_fill(svg, "book", book)?;
    out = set_fill(&out, "pages", pages)?;
    if let Some(w) = word {
        out = set_fill(&out, "wordmark", w)?;
    }
    Ok(out)
}

/// Width, height and inner markup of an SVG file (what sits inside the root element).
fn parts(svg: &str) -> Result<(f64, f64, String), String> {
    let open_end = svg.find('>').ok_or("no root element")?;
    let head = &svg[..open_end];
    let num = |k: &str| -> Result<f64, String> {
        let at = head.find(&format!(" {k}=\"")).ok_or(format!("root has no {k}"))? + k.len() + 3;
        let end = head[at..].find('"').ok_or("unterminated attribute")?;
        head[at..at + end].parse::<f64>().map_err(|e| format!("{k}: {e}"))
    };
    let close = svg.rfind("</svg>").ok_or("no closing tag")?;
    Ok((num("width")?, num("height")?, svg[open_end + 1..close].to_string()))
}

fn mark_paths(book_d: &str, pages_d: &str, book: &str, pages: &str) -> String {
    format!(
        "<path id=\"book\" fill=\"{book}\" d=\"{book_d}\"/>\n<path id=\"pages\" fill=\"{pages}\" d=\"{pages_d}\"/>"
    )
}

/// A square tile: `bg` background, the mark in `fg`, `frac` of the tile wide, centred.
fn tile_svg(size: u32, bg: &str, fg: &str, frac: f64, book_d: &str, pages_d: &str) -> String {
    let s = f64::from(size);
    let k = s * frac / 50.0;
    let (tx, ty) = (s / 2.0 - 32.0 * k, s / 2.0 - 35.5 * k);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" width=\"{size}\" height=\"{size}\">\n<rect width=\"{size}\" height=\"{size}\" fill=\"{bg}\"/>\n<g transform=\"translate({tx:.3} {ty:.3}) scale({k:.5})\">\n{}\n</g>\n</svg>\n",
        mark_paths(book_d, pages_d, fg, fg)
    )
}

/// A canvas of the given size with a background and placed pieces: (inner markup, its width,
/// its height, x, y, scale).
fn canvas_svg(w: u32, h: u32, bg: &str, pieces: &[(String, f64, f64, f64, f64, f64)]) -> String {
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"{bg}\"/>\n"
    );
    for (inner, _, _, x, y, k) in pieces {
        s.push_str(&format!("<g transform=\"translate({x:.3} {y:.3}) scale({k:.5})\">{inner}</g>\n"));
    }
    s.push_str("</svg>\n");
    s
}

/// The renderer: usvg's options with Readex Pro in the font database, so the draft wordmarks
/// (live text) render. `design/fonts` holds the TrueType source; the woff2 in `static/fonts` is
/// the same typeface but usvg's database reads only TrueType.
pub struct Renderer {
    opt: usvg::Options<'static>,
}

impl Renderer {
    pub fn new(root: &Path) -> Result<Self, String> {
        let mut opt = usvg::Options::default();
        let db = opt.fontdb_mut();
        let font = root.join("design/fonts/ReadexPro-VF.ttf");
        let data = std::fs::read(&font).map_err(|e| format!("{}: {e}", font.display()))?;
        db.load_font_data(data);
        if db.is_empty() {
            return Err(format!("{}: no font face loaded", font.display()));
        }
        Ok(Self { opt })
    }

    /// Renders an SVG to a PNG `width` pixels wide (the height keeps the aspect ratio).
    pub fn png(&self, svg: &str, width: u32) -> Result<Vec<u8>, String> {
        let tree = usvg::Tree::from_str(svg, &self.opt).map_err(|e| format!("svg: {e}"))?;
        let k = width as f32 / tree.size().width();
        let height = ((tree.size().height() * k).round() as u32).max(1);
        let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or("empty pixmap")?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pixmap.as_mut());
        pixmap.encode_png().map_err(|e| format!("png: {e}"))
    }
}

/// A `.ico` holding PNG images (supported since Windows Vista and by every browser).
fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend((images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, png) in images {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend([dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in images {
        out.extend(png);
    }
    out
}

const XML_HEAD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- Generated by tools/brand from brand/source/mark.svg. Do not edit. -->\n";
const ANDROID_NS: &str = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";

/// The adaptive icon's foreground and monochrome layers: the mark at 95% of its own size,
/// centred in the 108 dp canvas, which keeps its corners inside the 66 dp safe circle.
fn android_mark(fill: &str, book_d: &str, pages_d: &str) -> String {
    let s = 0.95_f64;
    let (tx, ty) = (54.0 - 32.0 * s, 54.0 - 35.5 * s);
    format!(
        "{XML_HEAD}<vector {ANDROID_NS}\n    android:width=\"108dp\"\n    android:height=\"108dp\"\n    android:viewportWidth=\"108\"\n    android:viewportHeight=\"108\">\n  <group\n      android:scaleX=\"{s}\"\n      android:scaleY=\"{s}\"\n      android:translateX=\"{tx:.3}\"\n      android:translateY=\"{ty:.3}\">\n    <path android:fillColor=\"{fill}\" android:pathData=\"{book_d}\"/>\n    <path android:fillColor=\"{fill}\" android:pathData=\"{pages_d}\"/>\n  </group>\n</vector>\n"
    )
}

fn android_background() -> String {
    format!(
        "{XML_HEAD}<vector {ANDROID_NS}\n    android:width=\"108dp\"\n    android:height=\"108dp\"\n    android:viewportWidth=\"108\"\n    android:viewportHeight=\"108\">\n  <path android:fillColor=\"{INK}\" android:pathData=\"M0,0h108v108h-108z\"/>\n</vector>\n"
    )
}

fn android_adaptive() -> String {
    format!(
        "{XML_HEAD}<adaptive-icon {ANDROID_NS}>\n    <background android:drawable=\"@drawable/ic_launcher_background\"/>\n    <foreground android:drawable=\"@drawable/ic_launcher_foreground\"/>\n    <monochrome android:drawable=\"@drawable/ic_launcher_monochrome\"/>\n</adaptive-icon>\n"
    )
}

fn manifest() -> String {
    let icon = |src: &str, size: u32, purpose: &str| {
        format!("    {{ \"src\": \"{src}\", \"sizes\": \"{size}x{size}\", \"type\": \"image/png\", \"purpose\": \"{purpose}\" }}")
    };
    format!(
        "{{\n  \"name\": \"{NAME_AR}\",\n  \"short_name\": \"{NAME_AR}\",\n  \"lang\": \"ar\",\n  \"dir\": \"rtl\",\n  \"id\": \"/\",\n  \"start_url\": \"/\",\n  \"scope\": \"/\",\n  \"display\": \"standalone\",\n  \"background_color\": \"{INK}\",\n  \"theme_color\": \"{WHITE}\",\n  \"icons\": [\n{},\n{},\n{}\n  ]\n}}\n",
        icon("/icon-192.png", 192, "any"),
        icon("/icon-512.png", 512, "any"),
        icon("/icon-maskable-512.png", 512, "maskable"),
    )
}

fn favicon_svg(book_d: &str, pages_d: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"7 13 50 45\" width=\"50\" height=\"45\">\n<title>Manbitna</title>\n<!-- Generated by tools/brand from brand/source/mark.svg. One colour: ink, white in dark mode. -->\n<style>path{{fill:{INK}}}@media (prefers-color-scheme:dark){{path{{fill:{WHITE}}}}}</style>\n<path id=\"book\" d=\"{book_d}\"/>\n<path id=\"pages\" d=\"{pages_d}\"/>\n</svg>\n"
    )
}

/// Builds every output.
pub fn generate(root: &Path) -> Result<Vec<Output>, String> {
    let r = Renderer::new(root)?;
    let master = read(root, "brand/source/mark.svg")?;
    let (book_d, pages_d) = (path_d(&master, "book")?, path_d(&master, "pages")?);
    let lock_ar = read(root, "brand/source/lockup-ar.svg")?;
    let lock_lat = read(root, "brand/source/lockup-lat.svg")?;
    for (name, src) in [("lockup-ar", &lock_ar), ("lockup-lat", &lock_lat)] {
        if path_d(src, "book")? != book_d || path_d(src, "pages")? != pages_d {
            return Err(format!("brand/source/{name}.svg: icon geometry differs from mark.svg"));
        }
        if !src.contains("data-status=\"draft\"") {
            return Err(format!("brand/source/{name}.svg: the wordmark must carry data-status=\"draft\" until FR-011 is decided"));
        }
    }
    let palettes = palettes(root)?;

    let mut out: Vec<Output> = Vec::new();
    let mut put = |path: &str, bytes: Vec<u8>| out.push((path.to_string(), bytes));
    let svg = |s: String| s.into_bytes();

    // 1. mark.svg: ink, white, and a school colourway per palette (3. mark-school-<palette>.svg).
    let ink_mark = recolour(&master, INK, INK, None)?;
    let white_mark = recolour(&master, WHITE, WHITE, None)?;
    put("brand/export/mark.svg", svg(ink_mark.clone()));
    put("brand/export/mark-white.svg", svg(white_mark.clone()));
    put("static/brand/mark-ink.png", r.png(&ink_mark, 96)?);
    for p in &palettes {
        let mark = recolour(&master, &p.main, &p.second, None)?;
        put(&format!("static/brand/mark-{}.png", p.id), r.png(&mark, 96)?);
        for size in [192, 512] {
            let tile = tile_svg(size, &p.main, WHITE, 0.6, &book_d, &pages_d);
            put(&format!("static/brand/install/{}-{size}.png", p.id), r.png(&tile, size)?);
        }
        put(&format!("brand/export/mark-school-{}.svg", p.id), svg(mark));
    }

    // 2. mark-<size>.png, ink and white.
    for size in MARK_SIZES {
        put(&format!("brand/export/mark-{size}.png"), r.png(&ink_mark, size)?);
        put(&format!("brand/export/mark-white-{size}.png"), r.png(&white_mark, size)?);
    }

    // 4, 5. lockups.
    let mut lockups = Vec::new();
    for (name, src) in [("lockup-ar", &lock_ar), ("lockup-lat", &lock_lat)] {
        let white = recolour(src, WHITE, WHITE, Some(WHITE))?;
        put(&format!("brand/export/{name}.svg"), svg(src.clone()));
        put(&format!("brand/export/{name}-white.svg"), svg(white.clone()));
        put(&format!("brand/export/{name}.png"), r.png(src, 1200)?);
        put(&format!("brand/export/{name}-white.png"), r.png(&white, 1200)?);
        lockups.push(parts(&white)?);
    }

    // 6. favicon.svg, 7. favicon.ico (ink tile, white mark), 8. apple-touch-icon.png.
    let favicon = favicon_svg(&book_d, &pages_d);
    let tile = |size: u32, frac: f64| tile_svg(size, INK, WHITE, frac, &book_d, &pages_d);
    let ico_bytes = ico(&[(16, r.png(&tile(16, 0.72), 16)?), (32, r.png(&tile(32, 0.72), 32)?), (48, r.png(&tile(48, 0.68), 48)?)]);
    let apple = r.png(&tile(180, 0.6), 180)?;
    let icon192 = r.png(&tile(192, 0.6), 192)?;
    let icon512 = r.png(&tile(512, 0.6), 512)?;
    // Maskable: the mark stays inside the central 80% circle of the safe zone.
    let maskable = r.png(&tile(512, 0.5), 512)?;
    put("brand/export/favicon.svg", svg(favicon.clone()));
    put("brand/export/favicon.ico", ico_bytes.clone());
    put("brand/export/apple-touch-icon.png", apple.clone());
    // 9. manifest icons.
    put("brand/export/icon-192.png", icon192.clone());
    put("brand/export/icon-512.png", icon512.clone());
    put("brand/export/icon-maskable-512.png", maskable.clone());

    // 10-12. Android adaptive icon (foreground, background, monochrome).
    let fg = android_mark(WHITE, &book_d, &pages_d);
    let bg = android_background();
    let mono = android_mark("#000000", &book_d, &pages_d);
    let adaptive = android_adaptive();
    put("brand/export/android/ic_launcher_foreground.xml", svg(fg.clone()));
    put("brand/export/android/ic_launcher_background.xml", svg(bg.clone()));
    put("brand/export/android/ic_launcher_monochrome.xml", svg(mono.clone()));
    let res = "android/app/src/main/res";
    put(&format!("{res}/drawable/ic_launcher_foreground.xml"), svg(fg));
    put(&format!("{res}/drawable/ic_launcher_background.xml"), svg(bg));
    put(&format!("{res}/drawable/ic_launcher_monochrome.xml"), svg(mono));
    put(&format!("{res}/mipmap-anydpi-v26/ic_launcher.xml"), svg(adaptive));

    // 13. Play icon, 14. feature graphic (ink, white Arabic lockup).
    put("brand/export/play/icon-512.png", r.png(&tile(512, 0.6), 512)?);
    let (aw, ah, white_ai) = &lockups[0];
    let k = 300.0 / ah;
    let feature = canvas_svg(1024, 500, INK, &[(white_ai.clone(), *aw, *ah, (1024.0 - aw * k) / 2.0, 100.0, k)]);
    put("brand/export/play/feature-1024x500.png", r.png(&feature, 1024)?);

    // 15. social preview: ink, both white lockups (each its own lockup, never stacked in one).
    let (lw, lh, white_li) = &lockups[1];
    let k = 0.85;
    let social = canvas_svg(
        1280,
        640,
        INK,
        &[
            (white_ai.clone(), *aw, *ah, (1280.0 - aw * k) / 2.0, 12.0, k),
            (white_li.clone(), *lw, *lh, (1280.0 - lw * k) / 2.0, 322.0, k),
        ],
    );
    put("brand/export/social-preview.png", r.png(&social, 1280)?);

    // 16. email headers: white band, the Arabic lockup at the right, a 8 px bar at the bottom.
    let mut heads: Vec<(String, String, String)> = vec![("ink".into(), INK.into(), INK.into())];
    heads.extend(palettes.iter().map(|p| (p.id.clone(), p.main.clone(), p.second.clone())));
    for (id, main, second) in heads {
        let coloured = recolour(&lock_ar, &main, &second, Some(INK))?;
        let (w, h, inner) = parts(&coloured)?;
        let k = 112.0 / h;
        let mut s = canvas_svg(600, 120, WHITE, &[(inner, w, h, 600.0 - w * k, 0.0, k)]);
        s = s.replace("</svg>\n", &format!("<rect y=\"112\" width=\"600\" height=\"8\" fill=\"{main}\"/>\n</svg>\n"));
        put(&format!("brand/export/email-header-{id}.png"), r.png(&s, 600)?);
    }

    // The web: manifest, favicons and the manifest icons, served from static/.
    put("static/manifest.webmanifest", manifest().into_bytes());
    put("static/favicon.svg", svg(favicon));
    put("static/favicon.ico", ico_bytes);
    put("static/apple-touch-icon.png", apple);
    put("static/icon-192.png", icon192);
    put("static/icon-512.png", icon512);
    put("static/icon-maskable-512.png", maskable);

    Ok(out)
}

/// Writes the outputs that differ from the files on disk; returns the paths written.
pub fn write(root: &Path, outputs: &[Output]) -> Result<Vec<String>, String> {
    let mut changed = Vec::new();
    for (rel, bytes) in outputs {
        let path = root.join(rel);
        if std::fs::read(&path).map(|old| old == *bytes).unwrap_or(false) {
            continue;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{rel}: {e}"))?;
        changed.push(rel.clone());
    }
    Ok(changed)
}

/// The outputs whose committed bytes differ from a fresh build (or that are missing).
pub fn stale(root: &Path, outputs: &[Output]) -> Vec<String> {
    outputs
        .iter()
        .filter(|(rel, bytes)| std::fs::read(root.join(rel)).map(|old| old != *bytes).unwrap_or(true))
        .map(|(rel, _)| rel.clone())
        .collect()
}

/// Shared by `main` and the tests: the repository root.
pub fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

