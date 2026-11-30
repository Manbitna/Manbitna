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
