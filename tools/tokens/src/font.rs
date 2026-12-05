//! Typeface coverage (data-model.md `Typeface.coverage`): reads the `cmap` table of a TrueType
//! font and reports which characters of the sample set it cannot map.
//!
//! Only plain `.ttf` (sfnt) is parsed: cmap formats 4 and 12. The web `.woff2` subsets are
//! Brotli-compressed and are not inspected; the Android TTFs come from the same subset script.

use std::collections::BTreeSet;

/// Characters every Manbitna typeface must cover: Arabic letters and marks, Arabic-Indic and
/// Western digits, Latin-1 letters (French accents) and the punctuation used in school text.
pub fn sample_chars() -> BTreeSet<char> {
    let mut set = BTreeSet::new();
    let mut range = |a: u32, b: u32| {
        for c in a..=b {
            if let Some(ch) = char::from_u32(c) {
                set.insert(ch);
            }
        }
    };
    range(0x0621, 0x063A); // hamza .. ghain
    range(0x0641, 0x064A); // feh .. yeh
    range(0x064B, 0x0652); // fathatan .. sukun (marks)
    range(0x0660, 0x0669); // Arabic-Indic digits
    range(0x0030, 0x0039); // Western digits
    range(0x0041, 0x005A); // A-Z
    range(0x0061, 0x007A); // a-z
    range(0x00C0, 0x00D6); // Latin-1 letters
    range(0x00D8, 0x00F6);
    range(0x00F8, 0x00FF);
    for ch in " .,:;!?()-/%+=\"'\u{060C}\u{061B}\u{061F}\u{00AB}\u{00BB}".chars() {
        set.insert(ch);
    }
    set
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(o)?, *d.get(o + 1)?]))
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*d.get(o)?, *d.get(o + 1)?, *d.get(o + 2)?, *d.get(o + 3)?]))
}

/// All code points a TrueType font maps (union over its Unicode cmap subtables).
pub fn mapped_chars(font: &[u8]) -> Result<BTreeSet<u32>, String> {
    let tag = u32_at(font, 0).ok_or("font too short")?;
    if tag != 0x0001_0000 && tag != 0x7472_7565 && tag != 0x4F54_544F {
        return Err("not a TrueType/OpenType (sfnt) font".to_string());
    }
    let n_tables = u16_at(font, 4).ok_or("font too short")? as usize;
    let mut cmap = None;
    for i in 0..n_tables {
        let rec = 12 + i * 16;
        if font.get(rec..rec + 4) == Some(b"cmap") {
            cmap = Some(u32_at(font, rec + 8).ok_or("bad table record")? as usize);
        }
    }
    let cmap = cmap.ok_or("font has no cmap table")?;
    let n_sub = u16_at(font, cmap + 2).ok_or("bad cmap")? as usize;
    let mut out = BTreeSet::new();
    for i in 0..n_sub {
        let rec = cmap + 4 + i * 8;
        let platform = u16_at(font, rec).ok_or("bad cmap record")?;
        let encoding = u16_at(font, rec + 2).ok_or("bad cmap record")?;
        let unicode = platform == 0 || (platform == 3 && (encoding == 1 || encoding == 10));
        if !unicode {
            continue;
        }
        let sub = cmap + u32_at(font, rec + 4).ok_or("bad cmap record")? as usize;
        match u16_at(font, sub).ok_or("bad subtable")? {
            4 => read_format4(font, sub, &mut out)?,
            12 => read_format12(font, sub, &mut out)?,
            _ => {}
        }
    }
    Ok(out)
}

fn read_format4(d: &[u8], sub: usize, out: &mut BTreeSet<u32>) -> Result<(), String> {
    let bad = || "bad cmap format 4".to_string();
    let seg_x2 = u16_at(d, sub + 6).ok_or_else(bad)? as usize;
    let segs = seg_x2 / 2;
    let ends = sub + 14;
    let starts = ends + seg_x2 + 2;
    let deltas = starts + seg_x2;
    let range_offsets = deltas + seg_x2;
    for s in 0..segs {
        let end = u16_at(d, ends + s * 2).ok_or_else(bad)? as u32;
        let start = u16_at(d, starts + s * 2).ok_or_else(bad)? as u32;
        let delta = u16_at(d, deltas + s * 2).ok_or_else(bad)?;
        let ro_pos = range_offsets + s * 2;
        let ro = u16_at(d, ro_pos).ok_or_else(bad)? as usize;
        if start > end || start == 0xFFFF {
            continue;
        }
        for c in start..=end {
            let glyph = if ro == 0 {
                (c as u16).wrapping_add(delta)
            } else {
                let g = u16_at(d, ro_pos + ro + (c - start) as usize * 2).ok_or_else(bad)?;
                if g == 0 { 0 } else { g.wrapping_add(delta) }
            };
            if glyph != 0 {
                out.insert(c);
            }
        }
    }
    Ok(())
}

fn read_format12(d: &[u8], sub: usize, out: &mut BTreeSet<u32>) -> Result<(), String> {
    let bad = || "bad cmap format 12".to_string();
    let n = u32_at(d, sub + 12).ok_or_else(bad)? as usize;
    for g in 0..n {
        let o = sub + 16 + g * 12;
        let start = u32_at(d, o).ok_or_else(bad)?;
        let end = u32_at(d, o + 4).ok_or_else(bad)?;
        let first_glyph = u32_at(d, o + 8).ok_or_else(bad)?;
        for c in start..=end.min(start + 0x1_0000) {
            if first_glyph + (c - start) != 0 {
                out.insert(c);
            }
        }
    }
    Ok(())
}

/// Characters of [`sample_chars`] the font cannot map.
pub fn missing_chars(font: &[u8]) -> Result<Vec<char>, String> {
    let mapped = mapped_chars(font)?;
    Ok(sample_chars().into_iter().filter(|c| !mapped.contains(&(*c as u32))).collect())
}

/// Builds a minimal sfnt with one format-4 cmap mapping the given inclusive ranges (all to a
/// non-zero glyph). Used by tests.
pub fn synthetic_font(ranges: &[(u16, u16)]) -> Vec<u8> {
    let mut segs: Vec<(u16, u16)> = ranges.to_vec();
    segs.push((0xFFFF, 0xFFFF));
    let n = segs.len() as u16;
    let mut sub = Vec::new();
    let length = 16 + 8 * n as usize;
    sub.extend(4u16.to_be_bytes());
    sub.extend((length as u16).to_be_bytes());
    sub.extend(0u16.to_be_bytes());
    sub.extend((n * 2).to_be_bytes());
    sub.extend([0u8; 6]); // searchRange, entrySelector, rangeShift (unused by the reader)
    for (_, e) in &segs {
        sub.extend(e.to_be_bytes());
    }
    sub.extend(0u16.to_be_bytes());
    for (s, _) in &segs {
        sub.extend(s.to_be_bytes());
    }
    for (s, _) in &segs {
        // glyph = c + delta; pick delta so glyph id is 1 for the first char of the segment.
        sub.extend((1u16.wrapping_sub(*s)).to_be_bytes());
    }
    for _ in &segs {
        sub.extend(0u16.to_be_bytes());
    }
    let mut cmap = Vec::new();
    cmap.extend(0u16.to_be_bytes());
    cmap.extend(1u16.to_be_bytes());
    cmap.extend(3u16.to_be_bytes());
    cmap.extend(1u16.to_be_bytes());
    cmap.extend(12u32.to_be_bytes());
    cmap.extend(&sub);
    let mut font = Vec::new();
    font.extend(0x0001_0000u32.to_be_bytes());
    font.extend(1u16.to_be_bytes());
    font.extend([0u8; 6]);
    font.extend(b"cmap");
    font.extend(0u32.to_be_bytes());
    font.extend(28u32.to_be_bytes());
    font.extend((cmap.len() as u32).to_be_bytes());
    font.extend(&cmap);
    font
}

// ---------------------------------------------------------------------------------------------
// Vertical metrics and the Arabic advance, for the metric-matched fallback (012 research R2, FR-039)
// ---------------------------------------------------------------------------------------------

/// The metrics a fallback face is matched on, in font units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub units_per_em: f64,
    /// `hhea` ascender and descender (as a positive depth) and line gap.
    pub ascent: f64,
    pub descent: f64,
    pub line_gap: f64,
    /// Mean advance of the Arabic letters U+0621–063A and U+0641–064A (isolated forms).
    pub avg_advance: f64,
}

fn i16_at(d: &[u8], o: usize) -> Option<i16> {
    u16_at(d, o).map(|v| v as i16)
}

/// The offset of the table `tag`, if the font has it.
fn table(font: &[u8], tag: &[u8; 4]) -> Option<usize> {
    let n = u16_at(font, 4)? as usize;
    (0..n).map(|i| 12 + i * 16).find(|rec| font.get(*rec..rec + 4) == Some(&tag[..])).and_then(|rec| u32_at(font, rec + 8)).map(|o| o as usize)
}

/// The glyph of `cp` through the font's Unicode cmap (formats 4 and 12), 0 when unmapped.
fn glyph_of(font: &[u8], cp: u32) -> Option<u32> {
    let cmap = table(font, b"cmap")?;
    let n_sub = u16_at(font, cmap + 2)? as usize;
    for i in 0..n_sub {
        let rec = cmap + 4 + i * 8;
        let (platform, encoding) = (u16_at(font, rec)?, u16_at(font, rec + 2)?);
        if !(platform == 0 || (platform == 3 && (encoding == 1 || encoding == 10))) {
            continue;
        }
        let sub = cmap + u32_at(font, rec + 4)? as usize;
        let g = match u16_at(font, sub)? {
            4 => {
                let seg2 = u16_at(font, sub + 6)? as usize;
                let ends = sub + 14;
                let starts = ends + seg2 + 2;
                let deltas = starts + seg2;
                let ranges = deltas + seg2;
                (0..seg2 / 2).find_map(|s| {
                    let (end, start) = (u16_at(font, ends + 2 * s)? as u32, u16_at(font, starts + 2 * s)? as u32);
                    if cp < start || cp > end {
                        return None;
                    }
                    let delta = u16_at(font, deltas + 2 * s)? as u32;
                    let ro = u16_at(font, ranges + 2 * s)? as usize;
                    if ro == 0 {
                        return Some((cp + delta) & 0xFFFF);
                    }
                    let g = u16_at(font, ranges + 2 * s + ro + 2 * (cp - start) as usize)? as u32;
                    Some(if g == 0 { 0 } else { (g + delta) & 0xFFFF })
                })
            }
            12 => {
                let groups = u32_at(font, sub + 12)? as usize;
                (0..groups).find_map(|k| {
                    let at = sub + 16 + 12 * k;
                    let (start, end, glyph) = (u32_at(font, at)?, u32_at(font, at + 4)?, u32_at(font, at + 8)?);
                    (start..=end).contains(&cp).then_some(glyph + (cp - start))
                })
            }
            _ => None,
        };
        if let Some(g) = g.filter(|g| *g != 0) {
            return Some(g);
        }
    }
    None
}

/// The [`Metrics`] of a TrueType font (the subset Android files of the catalog are the web fonts'
/// own outlines and metrics; the woff2 files are compressed).
pub fn metrics(font: &[u8]) -> Result<Metrics, String> {
    let head = table(font, b"head").ok_or("font has no head table")?;
    let hhea = table(font, b"hhea").ok_or("font has no hhea table")?;
    let hmtx = table(font, b"hmtx").ok_or("font has no hmtx table")?;
    let bad = || "bad metrics tables".to_string();
    let n_metrics = u16_at(font, hhea + 34).ok_or_else(bad)? as u32;
    let advance = |g: u32| u16_at(font, hmtx + 4 * g.min(n_metrics.saturating_sub(1)) as usize).map(f64::from);
    let advances: Vec<f64> = (0x0621..=0x063A_u32).chain(0x0641..=0x064A).filter_map(|cp| glyph_of(font, cp)).filter_map(advance).collect();
    if advances.is_empty() {
        return Err("font maps no Arabic letter".to_string());
    }
    Ok(Metrics {
        units_per_em: f64::from(u16_at(font, head + 18).ok_or_else(bad)?),
        ascent: f64::from(i16_at(font, hhea + 4).ok_or_else(bad)?),
        descent: f64::from(i16_at(font, hhea + 6).ok_or_else(bad)?).abs(),
        line_gap: f64::from(i16_at(font, hhea + 8).ok_or_else(bad)?),
        avg_advance: advances.iter().sum::<f64>() / advances.len() as f64,
    })
}

/// The `@font-face` descriptors (percentages) that make `reference` take the room of `web`:
/// `size-adjust` matches the Arabic advance, then each override (which size-adjust also scales)
/// brings the vertical metrics back to the web font's. Returns (size, ascent, descent, line gap).
pub fn fallback_adjust(web: &Metrics, reference: &Metrics) -> (f64, f64, f64, f64) {
    let size = (web.avg_advance / web.units_per_em) / (reference.avg_advance / reference.units_per_em);
    let o = |v: f64| 100.0 * v / web.units_per_em / size;
    (100.0 * size, o(web.ascent), o(web.descent), o(web.line_gap))
}

#[cfg(test)]
mod metric_tests {
    use super::*;

    #[test]
    fn the_fallback_matches_the_advance_then_restores_the_vertical_metrics() {
        let web = Metrics { units_per_em: 1000.0, ascent: 1085.0, descent: 415.0, line_gap: 0.0, avg_advance: 632.58 };
        let reference = Metrics { units_per_em: 1000.0, ascent: 1374.0, descent: 738.0, line_gap: 0.0, avg_advance: 668.0 };
        let (size, ascent, descent, gap) = fallback_adjust(&web, &reference);
        assert!((size - 94.698).abs() < 0.01, "{size}");
        // Scaled by size-adjust, the overrides give back the web font's 108.5 % and 41.5 %.
        assert!((ascent * size / 100.0 - 108.5).abs() < 1e-9);
        assert!((descent * size / 100.0 - 41.5).abs() < 1e-9);
        assert_eq!(gap, 0.0);
    }

    #[test]
    fn the_subset_plex_font_reads_its_metrics() {
        let root = crate::find_root(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let bytes = std::fs::read(root.join("android/app/src/main/res/font/plex_arabic_400.ttf")).unwrap();
        let m = metrics(&bytes).unwrap();
        assert_eq!((m.units_per_em, m.ascent, m.descent, m.line_gap), (1000.0, 1085.0, 415.0, 0.0));
        assert!(m.avg_advance > 500.0 && m.avg_advance < 800.0, "{}", m.avg_advance);
    }
}
