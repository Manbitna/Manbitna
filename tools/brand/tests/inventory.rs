//! Brand inventory (feature 009 T074, contracts/brand-assets.md, quickstart D15): every file of the
//! 16-entry inventory exists with the right size and colourway, the lockups are marked `draft`
//! while FR-011 is undecided, and the committed files match a fresh build.

use std::path::{Path, PathBuf};

use brand::{palettes, path_d, INK, MARK_SIZES, WHITE};

fn root() -> &'static Path {
    brand::repo_root()
}

fn text(rel: &str) -> String {
    let p: PathBuf = root().join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel} is missing or unreadable: {e}"))
}

fn bytes(rel: &str) -> Vec<u8> {
    std::fs::read(root().join(rel)).unwrap_or_else(|e| panic!("{rel} is missing: {e}"))
}

/// (width, height) of a PNG, from its IHDR.
fn png_size(rel: &str) -> (u32, u32) {
    let b = bytes(rel);
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n", "{rel} is not a PNG");
    assert_eq!(&b[12..16], b"IHDR", "{rel}: no IHDR");
    (
        u32::from_be_bytes(b[16..20].try_into().unwrap()),
        u32::from_be_bytes(b[20..24].try_into().unwrap()),
    )
}

/// The `fill` values of an SVG's elements, upper-cased, in order.
fn fills(svg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(at) = rest.find("fill=\"") {
        rest = &rest[at + 6..];
        let end = rest.find('"').unwrap();
        out.push(rest[..end].to_uppercase());
    }
    out
}

fn assert_only_fills(rel: &str, allowed: &[&str]) {
    let svg = text(rel);
    let found = fills(&svg);
    assert!(!found.is_empty(), "{rel}: no fills");
    for f in &found {
        assert!(allowed.iter().any(|a| a.eq_ignore_ascii_case(f)), "{rel}: unexpected colour {f}");
    }
    assert!(!svg.contains("Gradient"), "{rel}: no gradients");
    assert!(!svg.contains("<filter"), "{rel}: no effects");
    assert!(!svg.contains("stroke="), "{rel}: no outlines");
}

#[test]
fn master_keeps_the_original_geometry() {
    let master = text("brand/source/mark.svg");
    let brand_html = text("crates/app/templates/components/brand.html");
    assert_eq!(master.matches("<path").count(), 2, "two paths");
    for id in ["book", "pages"] {
        let d = path_d(&master, id).unwrap();
        assert!(brand_html.contains(&format!("d=\"{d}\"")), "{id}: differs from the icon in brand.html");
    }
    assert!(master.contains("viewBox=\"7 13 50 45\""), "50 x 45 units");
}

#[test]
fn lockup_sources_are_live_draft_text_with_the_master_icon() {
    let master = text("brand/source/mark.svg");
    for (name, expect) in [("lockup-ar", "مَنبِتنا"), ("lockup-lat", "Manbitna")] {
        let src = text(&format!("brand/source/{name}.svg"));
        assert!(src.contains("data-status=\"draft\""), "{name}: wordmark must be marked draft (FR-011 undecided)");
        assert!(src.contains("font-family=\"Readex Pro\""), "{name}: live Readex Pro text");
        assert!(src.contains(&format!(">{expect}</text>")), "{name}: wordmark text");
        for id in ["book", "pages"] {
            assert_eq!(path_d(&src, id).unwrap(), path_d(&master, id).unwrap(), "{name}: {id} geometry");
        }
    }
    // Arabic: the icon sits to the right of the text; Latin: to the left.
    let ar = text("brand/source/lockup-ar.svg");
    let lat = text("brand/source/lockup-lat.svg");
    assert!(ar.contains("direction=\"rtl\"") && ar.contains("text-anchor=\"end\""));
    assert!(lat.contains("direction=\"ltr\"") && lat.contains("text-anchor=\"start\""));
}

#[test]
fn desktop_install_tiles_cover_every_palette() {
    let generic = text("static/manifest.webmanifest");
    assert!(generic.contains("/icon-512.png") && !generic.contains("/brand/install/"));
    for palette in palettes(root()).unwrap() {
        for size in [192, 512] {
            let path = format!("static/brand/install/{}-{size}.png", palette.id);
            assert_eq!(png_size(&path), (size, size));
        }
    }
}

#[test]
fn marks_in_ink_white_and_each_school_palette() {
    assert_only_fills("brand/export/mark.svg", &[INK]);
    assert_only_fills("brand/export/mark-white.svg", &[WHITE]);
    let palettes = palettes(root()).unwrap();
    assert_eq!(palettes.len(), 8, "the catalog offers eight palettes");
    for p in &palettes {
        let rel = format!("brand/export/mark-school-{}.svg", p.id);
        assert_only_fills(&rel, &[&p.main, &p.second]);
        let svg = text(&rel);
        assert!(svg.contains(&format!("id=\"book\" fill=\"{}\"", p.main)), "{rel}: book in main");
        assert!(svg.contains(&format!("id=\"pages\" fill=\"{}\"", p.second)), "{rel}: page lines in second");
    }
}

#[test]
fn mark_pngs_have_the_listed_sizes() {
    for size in MARK_SIZES {
        for name in [format!("mark-{size}.png"), format!("mark-white-{size}.png")] {
            let (w, h) = png_size(&format!("brand/export/{name}"));
            assert_eq!(w, size, "{name} width");
            assert_eq!(h, (f64::from(size) * 0.9).round() as u32, "{name} keeps the 10:9 icon ratio");
        }
    }
}

#[test]
fn lockups_are_ink_and_white_vectors_with_1200_wide_pngs_marked_draft() {
    for name in ["lockup-ar", "lockup-lat"] {
        assert_only_fills(&format!("brand/export/{name}.svg"), &[INK]);
        assert_only_fills(&format!("brand/export/{name}-white.svg"), &[WHITE]);
        for file in [format!("{name}.svg"), format!("{name}-white.svg")] {
            assert!(
                text(&format!("brand/export/{file}")).contains("data-status=\"draft\""),
                "{file}: wordmark marked draft while FR-011 is undecided"
            );
        }
        for file in [format!("{name}.png"), format!("{name}-white.png")] {
            assert_eq!(png_size(&format!("brand/export/{file}")).0, 1200, "{file} is 1200 wide");
        }
    }
}

#[test]
fn favicon_svg_is_ink_and_switches_to_white_in_dark_mode() {
    for rel in ["brand/export/favicon.svg", "static/favicon.svg"] {
        let svg = text(rel);
        assert!(svg.contains(&format!("fill:{INK}")), "{rel}: ink");
        assert!(svg.contains("prefers-color-scheme:dark"), "{rel}: dark-mode media query");
        assert!(svg.contains(&format!("fill:{WHITE}")), "{rel}: white in dark mode");
    }
}

#[test]
fn favicon_ico_holds_16_32_and_48() {
    for rel in ["brand/export/favicon.ico", "static/favicon.ico"] {
        let b = bytes(rel);
        assert_eq!(&b[..4], &[0, 0, 1, 0], "{rel}: ICO header");
        let n = u16::from_le_bytes([b[4], b[5]]) as usize;
        let sizes: Vec<u8> = (0..n).map(|i| b[6 + 16 * i]).collect();
        assert_eq!(sizes, vec![16, 32, 48], "{rel}");
    }
}

#[test]
fn tiles_and_play_assets_have_the_listed_sizes() {
    for (rel, size) in [
        ("brand/export/apple-touch-icon.png", (180, 180)),
        ("brand/export/icon-192.png", (192, 192)),
        ("brand/export/icon-512.png", (512, 512)),
        ("brand/export/icon-maskable-512.png", (512, 512)),
        ("brand/export/play/icon-512.png", (512, 512)),
        ("brand/export/play/feature-1024x500.png", (1024, 500)),
        ("brand/export/social-preview.png", (1280, 640)),
        ("static/apple-touch-icon.png", (180, 180)),
        ("static/icon-192.png", (192, 192)),
        ("static/icon-512.png", (512, 512)),
        ("static/icon-maskable-512.png", (512, 512)),
    ] {
        assert_eq!(png_size(rel), size, "{rel}");
    }
}

#[test]
fn email_headers_are_600_wide_one_per_palette_plus_ink() {
    let mut ids: Vec<String> = palettes(root()).unwrap().into_iter().map(|p| p.id).collect();
    ids.push("ink".into());
    for id in ids {
        let (w, h) = png_size(&format!("brand/export/email-header-{id}.png"));
        assert_eq!((w, h), (600, 120), "email-header-{id}");
    }
}

#[test]
fn email_marks_are_public_png_exports_of_the_existing_artwork() {
    assert_eq!(bytes("static/brand/mark-ink.png"), bytes("brand/export/mark-96.png"));
    let renderer = brand::Renderer::new(root()).unwrap();
    for palette in palettes(root()).unwrap() {
        let rel = format!("static/brand/mark-{}.png", palette.id);
        assert_eq!(png_size(&rel), (96, 86));
        let source = text(&format!("brand/export/mark-school-{}.svg", palette.id));
        assert_eq!(bytes(&rel), renderer.png(&source, 96).unwrap(), "{rel}");
    }
}

#[test]
fn android_adaptive_icon_layers() {
    let fg = text("brand/export/android/ic_launcher_foreground.xml");
    let bg = text("brand/export/android/ic_launcher_background.xml");
    let mono = text("brand/export/android/ic_launcher_monochrome.xml");
    for (name, xml) in [("foreground", &fg), ("background", &bg), ("monochrome", &mono)] {
        assert!(xml.contains("android:width=\"108dp\"") && xml.contains("android:viewportWidth=\"108\""), "{name}: 108 dp");
    }
    assert!(fg.contains("#FFFFFF") && !fg.contains(INK), "foreground: white mark");
    assert!(bg.contains(INK) && bg.matches("<path").count() == 1, "background: one solid ink layer");
    assert!(mono.matches("android:fillColor=").count() == 2, "monochrome: the two paths");
    let colours: std::collections::HashSet<&str> =
        mono.split("android:fillColor=\"").skip(1).map(|s| s.split('"').next().unwrap()).collect();
    assert_eq!(colours.len(), 1, "monochrome: a single colour");
    // The same files sit in the Android resources.
    for name in ["foreground", "background", "monochrome"] {
        assert_eq!(
            text(&format!("brand/export/android/ic_launcher_{name}.xml")),
            text(&format!("android/app/src/main/res/drawable/ic_launcher_{name}.xml")),
            "{name} in res/drawable"
        );
    }
    assert!(text("android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml").contains("<monochrome"));
}

#[test]
fn manifest_names_the_product_in_arabic_and_lists_the_icons() {
    let m: serde_json::Value = serde_json::from_str(&text("static/manifest.webmanifest")).unwrap();
    assert_eq!(m["name"], "مَنبِتنا");
    assert_eq!(m["lang"], "ar");
    assert_eq!(m["dir"], "rtl");
    let icons = m["icons"].as_array().unwrap();
    let srcs: Vec<&str> = icons.iter().map(|i| i["src"].as_str().unwrap()).collect();
    assert_eq!(srcs, ["/icon-192.png", "/icon-512.png", "/icon-maskable-512.png"]);
    assert_eq!(icons[2]["purpose"], "maskable");
    for i in icons {
        let file = format!("static{}", i["src"].as_str().unwrap());
        let n: u32 = i["sizes"].as_str().unwrap().split('x').next().unwrap().parse().unwrap();
        assert_eq!(png_size(&file), (n, n), "{file} matches its declared size");
    }
}

#[test]
fn generated_files_are_up_to_date() {
    let out = brand::generate(root()).unwrap();
    let stale = brand::stale(root(), &out);
    assert!(stale.is_empty(), "stale or missing, run `cargo run -p brand -- export`: {stale:?}");
}
