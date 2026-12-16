//! School logo files (feature 001 T055, T056; FR-004; data-model.md `School.logo_object_key`).
//!
//! A logo is a PNG, an SVG or a WebP of at most 512 KB. The type is decided from the bytes, never
//! from the name or the declared content type.
//!
//! **SVG is validated, not rewritten.** An SVG is a document that can carry script, external
//! references and styles, and it is served from the school's own origin. Cleaning one up (removing
//! the dangerous parts and keeping the rest) is a security filter that has to be right about every
//! corner of XML and SVG; refusing anything outside a short allow-list needs only a tokenizer. So
//! [`check`] accepts an SVG only when every element and attribute is on the allow-list below, and
//! refuses it otherwise with [`LogoError::UnsafeSvg`]; nothing is altered. Typical logo exports
//! (paths, shapes, groups, gradients, text) pass; a file with a `<script>`, `<style>`, `<image>`,
//! `<a>`, a filter, an event attribute, a DOCTYPE or entity, or a link that leaves the document is
//! refused, and the person is told to export a plain SVG or use a PNG. The server also serves every
//! logo with a locked-down `Content-Security-Policy`, so a logo opened on its own cannot run
//! anything even if this check were wrong.
//!
//! Pure: no I/O, no dependencies.

/// The largest logo, in bytes (512 KB).
pub const MAX_LOGO_BYTES: usize = 512 * 1024;

/// The three accepted formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoKind {
    Png,
    Svg,
    Webp,
}

impl LogoKind {
    pub fn content_type(self) -> &'static str {
        match self {
            LogoKind::Png => "image/png",
            LogoKind::Svg => "image/svg+xml",
            LogoKind::Webp => "image/webp",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            LogoKind::Png => "png",
            LogoKind::Svg => "svg",
            LogoKind::Webp => "webp",
        }
    }

    /// The kind of a file extension (`png`, `svg`, `webp`).
    pub fn from_extension(ext: &str) -> Option<LogoKind> {
        match ext {
            "png" => Some(LogoKind::Png),
            "svg" => Some(LogoKind::Svg),
            "webp" => Some(LogoKind::Webp),
            _ => None,
        }
    }

    /// The kind of a declared content type, ignoring parameters (`image/png; charset=x`).
    pub fn from_content_type(content_type: &str) -> Option<LogoKind> {
        match content_type
            .split(';')
            .next()?
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "image/png" => Some(LogoKind::Png),
            "image/svg+xml" => Some(LogoKind::Svg),
            "image/webp" => Some(LogoKind::Webp),
            _ => None,
        }
    }
}

/// Why a file is not a logo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogoError {
    /// Larger than [`MAX_LOGO_BYTES`].
    TooLarge,
    /// Empty, or none of PNG, SVG, WebP.
    UnsupportedType,
    /// An SVG that is not plain: the reason is for the log, not for the person.
    UnsafeSvg(&'static str),
}

/// Checks a file and says what it is.
pub fn check(bytes: &[u8]) -> Result<LogoKind, LogoError> {
    if bytes.len() > MAX_LOGO_BYTES {
        return Err(LogoError::TooLarge);
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() > 33 {
        return Ok(LogoKind::Png);
    }
    if bytes.len() > 20 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(LogoKind::Webp);
    }
    // An SVG starts with markup and names an `<svg` element near the top; anything else is no logo.
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
    let start = body
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(body.len());
    let top = &body[start..body.len().min(start + 4096)];
    if top.first() == Some(&b'<') && top.windows(4).any(|w| w == b"<svg") {
        check_svg(bytes)
            .map(|()| LogoKind::Svg)
            .map_err(LogoError::UnsafeSvg)
    } else {
        Err(LogoError::UnsupportedType)
    }
}

// ---------------------------------------------------------------------------------------------
// SVG allow-list

/// Elements a logo may contain. Names are exact: a prefixed or differently cased name is refused.
const ELEMENTS: [&str; 20] = [
    "svg",
    "g",
    "defs",
    "title",
    "desc",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "text",
    "tspan",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "use",
];

const MAX_DEPTH: usize = 32;

fn name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
}

/// Whether an `&` at the start of `rest` begins one of the five predefined entities.
fn predefined_entity(rest: &str) -> bool {
    ["&amp;", "&lt;", "&gt;", "&quot;", "&apos;"]
        .iter()
        .any(|e| rest.starts_with(e))
}

/// Text between tags: only the predefined entities, and nothing but white space outside the root.
fn text_ok(text: &str, inside_root: bool) -> Result<(), &'static str> {
    if !inside_root && !text.trim().is_empty() {
        return Err("text outside the root element");
    }
    for (i, c) in text.char_indices() {
        if c == '&' && !predefined_entity(&text[i..]) {
            return Err("an entity other than the five predefined ones");
        }
        if c == '\0' {
            return Err("a NUL character");
        }
    }
    Ok(())
}

/// Whether every `url(` in a value points at a fragment of this document (`url(#id)`).
fn urls_local(lower: &str) -> bool {
    let mut rest = lower;
    while let Some(i) = rest.find("url(") {
        let after = rest[i + 4..].trim_start_matches([' ', '\'', '"']);
        if !after.starts_with('#') {
            return false;
        }
        rest = &rest[i + 4..];
    }
    true
}

/// One attribute of an allowed element.
fn attribute_ok(element: &str, name: &str, value: &str) -> Result<(), &'static str> {
    if !name_ok(name) {
        return Err("an attribute name that is not plain");
    }
    let lname = name.to_ascii_lowercase();
    if lname.starts_with("on") {
        return Err("an event attribute");
    }
    if lname == "xmlns" {
        return match value {
            "http://www.w3.org/2000/svg" => Ok(()),
            _ => Err("a namespace other than SVG"),
        };
    }
    if lname == "xmlns:xlink" {
        return match value {
            "http://www.w3.org/1999/xlink" => Ok(()),
            _ => Err("an unknown namespace"),
        };
    }
    if name.contains(':') && !matches!(name, "xlink:href" | "xml:space") {
        return Err("a prefixed attribute");
    }
    if matches!(lname.as_str(), "href" | "xlink:href") {
        let allowed = matches!(element, "use" | "linearGradient" | "radialGradient");
        return if allowed && value.starts_with('#') && !value.contains(['\'', '"', '<']) {
            Ok(())
        } else {
            Err("a link that leaves the document")
        };
    }
    if matches!(
        lname.as_str(),
        "src" | "data" | "action" | "formaction" | "target" | "content" | "contentscripttype"
    ) {
        return Err("an attribute that loads or runs something");
    }
    if value.contains('<') || value.contains('\\') || value.contains('\0') {
        return Err("a value with markup or an escape");
    }
    // Entities in an attribute could spell out a scheme: only the five predefined ones, and the
    // check below then sees the characters they stand for.
    let mut decoded = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(i) = rest.find('&') {
        decoded.push_str(&rest[..i]);
        let tail = &rest[i..];
        let (entity, ch) = [
            ("&amp;", '&'),
            ("&lt;", '<'),
            ("&gt;", '>'),
            ("&quot;", '"'),
            ("&apos;", '\''),
        ]
        .into_iter()
        .find(|(e, _)| tail.starts_with(e))
        .ok_or("an entity other than the five predefined ones")?;
        decoded.push(ch);
        rest = &tail[entity.len()..];
    }
    decoded.push_str(rest);
    let lower = decoded.to_ascii_lowercase();
    let squashed: String = lower
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect();
    for bad in [
        "javascript:",
        "vbscript:",
        "data:",
        "http:",
        "https:",
        "ftp:",
        "file:",
        "expression(",
        "@import",
        "behavior:",
    ] {
        if squashed.contains(bad) {
            return Err("a script, a remote reference or an import in a value");
        }
    }
    if !urls_local(&lower) {
        return Err("a url() that leaves the document");
    }
    Ok(())
}

/// Validates an SVG against the allow-list. The error names the first thing outside it.
fn check_svg(bytes: &[u8]) -> Result<(), &'static str> {
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8 text")?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut stack: Vec<&str> = Vec::new();
    let mut seen_root = false;
    let mut i = 0;
    while i < text.len() {
        let Some(lt) = text[i..].find('<') else {
            text_ok(&text[i..], !stack.is_empty())?;
            break;
        };
        text_ok(&text[i..i + lt], !stack.is_empty())?;
        i += lt;
        let rest = &text[i..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").ok_or("an unterminated comment")?;
            i += end + 3;
        } else if rest.starts_with("<?xml") {
            if seen_root {
                return Err("an XML declaration after the root");
            }
            let end = rest.find("?>").ok_or("an unterminated XML declaration")?;
            if rest[1..end].contains('<') {
                return Err("markup inside the XML declaration");
            }
            i += end + 2;
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            return Err("a DOCTYPE, an entity, CDATA or a processing instruction");
        } else if let Some(close) = rest.strip_prefix("</") {
            let end = close.find('>').ok_or("an unterminated tag")?;
            let name = close[..end].trim();
            if stack.pop() != Some(name) {
                return Err("tags that do not nest");
            }
            i += 2 + end + 1;
        } else {
            // An opening tag: name, attributes, `>` or `/>`.
            let body = &rest[1..];
            let name_end = body
                .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
                .ok_or("an unterminated tag")?;
            let name = &body[..name_end];
            if !ELEMENTS.contains(&name) {
                return Err("an element outside the allow-list");
            }
            if stack.is_empty() {
                if seen_root || name != "svg" {
                    return Err("a root that is not a single <svg>");
                }
                seen_root = true;
            } else if name == "svg" {
                return Err("a nested <svg>");
            }
            let mut j = 1 + name_end;
            let mut self_closing = false;
            loop {
                let tail = &rest[j..];
                let trimmed = tail.trim_start();
                j += tail.len() - trimmed.len();
                if trimmed.starts_with("/>") {
                    self_closing = true;
                    j += 2;
                    break;
                }
                if trimmed.starts_with('>') {
                    j += 1;
                    break;
                }
                let eq = trimmed.find('=').ok_or("an attribute without a value")?;
                let attr = trimmed[..eq].trim();
                let after = trimmed[eq + 1..].trim_start();
                let quote = after
                    .chars()
                    .next()
                    .filter(|q| matches!(q, '"' | '\''))
                    .ok_or("an unquoted attribute value")?;
                let value_end = after[1..]
                    .find(quote)
                    .ok_or("an unterminated attribute value")?;
                attribute_ok(name, attr, &after[1..1 + value_end])?;
                // Consumed: the name, `=` and spaces, then the quote, the value and the quote.
                j += (trimmed.len() - after.len()) + 1 + value_end + 1;
            }
            i += j;
            if !self_closing {
                stack.push(name);
                if stack.len() > MAX_DEPTH {
                    return Err("elements nested too deeply");
                }
            }
        }
    }
    if !seen_root {
        return Err("no <svg> element");
    }
    if !stack.is_empty() {
        return Err("an element that is never closed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\nIDAT";
    const WEBP: &[u8] =
        b"RIFF\x1a\0\0\0WEBPVP8L\x0d\0\0\0/\0\0\0\x10\x07\x10\x11\x11\x88\x88\xfe\x07\0";
    const SVG: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<!-- a plain logo -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 64 64" width="64" height="64">
  <title>مدرسة السدر &amp; أصدقاؤها</title>
  <defs><linearGradient id="g"><stop offset="0" stop-color="#1D5C4A"/><stop offset="1" stop-color="#C9A227"/></linearGradient></defs>
  <g fill="url(#g)" stroke="none" transform="translate(2 2)">
    <path d="M7 13c9 0 17 4 23 10v5z"/>
    <circle cx="32" cy="32" r="10" style="opacity:.8"/>
    <use xlink:href="#g"/>
    <text x="4" y="60">س</text>
  </g>
</svg>"##;

    #[test]
    fn the_kind_comes_from_the_bytes() {
        assert_eq!(check(PNG), Ok(LogoKind::Png));
        assert_eq!(check(WEBP), Ok(LogoKind::Webp));
        assert_eq!(check(SVG.as_bytes()), Ok(LogoKind::Svg));
        assert_eq!(
            check(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
            Ok(LogoKind::Svg)
        );
        for not in [
            &b""[..],
            b"GIF89a....",
            b"\xff\xd8\xff\xe0 jpeg",
            b"%PDF-1.7",
            b"plain text",
            b"<html></html>",
        ] {
            assert_eq!(check(not), Err(LogoError::UnsupportedType), "{not:?}");
        }
        assert_eq!(
            LogoKind::from_content_type("image/SVG+xml; charset=utf-8"),
            Some(LogoKind::Svg)
        );
        assert_eq!(LogoKind::from_content_type("text/html"), None);
        assert_eq!(LogoKind::from_extension("webp"), Some(LogoKind::Webp));
        assert_eq!(LogoKind::Png.content_type(), "image/png");
    }

    #[test]
    fn the_size_limit_is_512_kb() {
        let mut big = PNG.to_vec();
        big.resize(MAX_LOGO_BYTES, 0);
        assert_eq!(check(&big), Ok(LogoKind::Png));
        big.push(0);
        assert_eq!(check(&big), Err(LogoError::TooLarge));
    }

    fn refused(svg: &str) -> &'static str {
        match check(svg.as_bytes()) {
            Err(LogoError::UnsafeSvg(why)) => why,
            other => panic!("expected a refusal of {svg}, got {other:?}"),
        }
    }

    #[test]
    fn svg_with_anything_active_or_remote_is_refused() {
        let wrap =
            |inner: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{inner}</svg>"#);
        for inner in [
            "<script>alert(1)</script>",
            "<script href=\"x.js\"/>",
            "<style>*{fill:red}</style>",
            "<foreignObject><div/></foreignObject>",
            "<image href=\"https://evil.example/x.png\"/>",
            "<a href=\"https://evil.example\"><path d=\"M0 0\"/></a>",
            "<path onload=\"alert(1)\" d=\"M0 0\"/>",
            "<path d=\"M0 0\" onclick=\"x()\"/>",
            "<use href=\"https://evil.example/a.svg#x\"/>",
            "<use xlink:href=\"data:image/svg+xml;base64,AAAA\"/>",
            "<path fill=\"url(https://evil.example/f.svg#x)\" d=\"M0 0\"/>",
            "<path style=\"fill:url('http://evil.example/x')\" d=\"M0 0\"/>",
            "<path style=\"background:javascript:alert(1)\" d=\"M0 0\"/>",
            "<path d=\"M0 0\" fill=\"java&#115;cript:x\"/>",
            "<animate attributeName=\"href\" values=\"javascript:alert(1)\"/>",
            "<set attributeName=\"onload\" to=\"x\"/>",
            "<filter id=\"f\"><feImage href=\"x\"/></filter>",
            "<svg:script xmlns:svg=\"http://www.w3.org/2000/svg\"/>",
            "<svg><path d=\"M0 0\"/></svg>",
            "<path d=\"M0 0\" xlink:foo=\"1\"/>",
            "<path d=\"M0 0\" fill=url(#a)/>",
        ] {
            let _ = refused(&wrap(inner));
        }
        for whole in [
            "<!DOCTYPE svg SYSTEM \"x.dtd\"><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            "<?xml version=\"1.0\"?><!DOCTYPE svg [<!ENTITY x \"y\">]><svg xmlns=\"http://www.w3.org/2000/svg\">&x;</svg>",
            "<svg xmlns=\"http://evil.example/ns\"/>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><![CDATA[x]]></svg>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0\"></svg>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg><svg/>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>trailing",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><?php echo 1 ?></svg>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"",
            "<svg xmlns=\"http://www.w3.org/2000/svg\">&#60;script&#62;</svg>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\">&nbsp;</svg>",
        ] {
            let _ = refused(whole);
        }
        // Not UTF-8.
        assert!(matches!(
            check(b"<svg xmlns=\"http://www.w3.org/2000/svg\">\xff</svg>"),
            Err(LogoError::UnsafeSvg(_))
        ));
    }

    #[test]
    fn deep_nesting_is_refused() {
        let deep = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg">{}{}</svg>"#,
            "<g>".repeat(MAX_DEPTH + 1),
            "</g>".repeat(MAX_DEPTH + 1)
        );
        assert_eq!(refused(&deep), "elements nested too deeply");
    }
}
