//! A small `multipart/form-data` reader (feature 001 T055: the logo upload).
//!
//! The Worker and the devserver hand a handler the whole body, which is at most a little over the
//! 512 KB limit of a logo, so this reads it from memory: no streaming, no temporary files, no
//! dependency. It reads what a browser's file form sends (RFC 7578) and nothing more: parts with a
//! `Content-Disposition: form-data; name="…"[; filename="…"]` and an optional `Content-Type`.
//! Anything that does not parse returns `None`, which handlers answer as an invalid request.

/// One part of the form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub data: Vec<u8>,
}

/// The boundary named by a `multipart/form-data; boundary=…` content type.
pub fn boundary(content_type: &str) -> Option<String> {
    let (kind, params) = content_type.split_once(';')?;
    if !kind.trim().eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }
    params
        .split(';')
        .find_map(|p| {
            let (k, v) = p.split_once('=')?;
            k.trim()
                .eq_ignore_ascii_case("boundary")
                .then(|| v.trim().trim_matches('"').to_string())
        })
        .filter(|b| !b.is_empty() && b.len() <= 200)
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from > haystack.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

/// The value of parameter `name` in a header value such as `form-data; name="logo"; filename="a.png"`.
fn param(header: &str, name: &str) -> Option<String> {
    header.split(';').skip(1).find_map(|p| {
        let (k, v) = p.split_once('=')?;
        k.trim()
            .eq_ignore_ascii_case(name)
            .then(|| v.trim().trim_matches('"').to_string())
    })
}

/// Splits a body into its parts. `None` when it is not well-formed.
pub fn parse(boundary: &str, body: &[u8]) -> Option<Vec<Part>> {
    let delimiter = format!("--{boundary}").into_bytes();
    let separator = [&b"\r\n"[..], &delimiter].concat();
    let mut parts = Vec::new();
    let mut pos = find(body, &delimiter, 0)? + delimiter.len();
    loop {
        if body[pos..].starts_with(b"--") {
            return Some(parts);
        }
        // The rest of the delimiter line (transport padding), then the part's headers.
        let line_end = find(body, b"\r\n", pos)?;
        if !body[pos..line_end].iter().all(u8::is_ascii_whitespace) {
            return None;
        }
        // The headers end at the first blank line; a part with no headers has it right here.
        let headers_end = find(body, b"\r\n\r\n", line_end)?;
        let headers =
            std::str::from_utf8(body.get(line_end + 2..headers_end).unwrap_or_default()).ok()?;
        let data_start = headers_end + 4;
        let data_end = find(body, &separator, data_start)?;
        let (mut name, mut filename, mut content_type) = (None, None, None);
        for line in headers.split("\r\n").filter(|l| !l.is_empty()) {
            let (key, value) = line.split_once(':')?;
            match key.trim().to_ascii_lowercase().as_str() {
                "content-disposition" => {
                    name = param(value, "name");
                    filename = param(value, "filename");
                }
                "content-type" => content_type = Some(value.trim().to_string()),
                _ => {}
            }
        }
        parts.push(Part {
            name: name?,
            filename,
            content_type,
            data: body[data_start..data_end].to_vec(),
        });
        pos = data_end + separator.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part to build: name, file name, content type, bytes.
    type Spec<'a> = (&'a str, Option<&'a str>, Option<&'a str>, &'a [u8]);

    fn body(boundary: &str, parts: &[Spec<'_>]) -> Vec<u8> {
        let mut out = b"preamble\r\n".to_vec();
        for (name, file, ctype, data) in parts {
            out.extend_from_slice(
                format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"")
                    .as_bytes(),
            );
            if let Some(f) = file {
                out.extend_from_slice(format!("; filename=\"{f}\"").as_bytes());
            }
            out.extend_from_slice(b"\r\n");
            if let Some(c) = ctype {
                out.extend_from_slice(format!("Content-Type: {c}\r\n").as_bytes());
            }
            out.extend_from_slice(b"\r\n");
            out.extend_from_slice(data);
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        out
    }

    #[test]
    fn the_boundary_is_read_from_the_content_type() {
        assert_eq!(
            boundary("multipart/form-data; boundary=----WebKitFormBoundaryAbC").as_deref(),
            Some("----WebKitFormBoundaryAbC")
        );
        assert_eq!(
            boundary("multipart/form-data; charset=utf-8; boundary=\"a b\"").as_deref(),
            Some("a b")
        );
        assert_eq!(boundary("application/x-www-form-urlencoded"), None);
        assert_eq!(boundary("multipart/form-data"), None);
        assert_eq!(boundary("multipart/form-data; boundary="), None);
    }

    #[test]
    fn a_file_and_a_field_are_read_with_binary_data_intact() {
        let png: Vec<u8> = vec![
            0x89, b'P', b'N', b'G', 0, 13, 10, 26, 10, b'-', b'-', 0xff, b'\r', b'\n', 0,
        ];
        let b = body(
            "XyZ",
            &[
                ("note", None, None, "مرحبا".as_bytes()),
                ("logo", Some("شعار.png"), Some("image/png"), &png),
            ],
        );
        let parts = parse("XyZ", &b).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(
            (parts[0].name.as_str(), parts[0].data.as_slice()),
            ("note", "مرحبا".as_bytes())
        );
        assert_eq!(parts[0].filename, None);
        assert_eq!(parts[1].name, "logo");
        assert_eq!(parts[1].filename.as_deref(), Some("شعار.png"));
        assert_eq!(parts[1].content_type.as_deref(), Some("image/png"));
        assert_eq!(parts[1].data, png);
    }

    #[test]
    fn an_empty_file_input_is_an_empty_part_and_malformed_bodies_are_refused() {
        let b = body(
            "B",
            &[("logo", Some(""), Some("application/octet-stream"), b"")],
        );
        let parts = parse("B", &b).unwrap();
        assert_eq!(parts[0].data, Vec::<u8>::new());
        assert_eq!(parts[0].filename.as_deref(), Some(""));
        assert_eq!(parse("B", b"no boundary here"), None);
        assert_eq!(
            parse(
                "B",
                b"--B\r\nContent-Disposition: form-data; name=\"x\"\r\n\r\nunterminated"
            ),
            None
        );
        assert_eq!(
            parse("B", b"--B\r\nContent-Type: text/plain\r\n\r\nx\r\n--B--"),
            None,
            "a part needs a name"
        );
        assert_eq!(parse("B", b"--B--").unwrap().len(), 0);
    }
}
