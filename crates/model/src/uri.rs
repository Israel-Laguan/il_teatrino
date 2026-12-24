//! Percent-encoded paths and data URIs.

fn unescape(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = text.get(i + 1..i + 3).filter(|h| bytes[i] == b'%' && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if let Some(hex) = hex {
            out.push(u8::from_str_radix(hex, 16).unwrap_or_default());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// Undo the percent encoding of a relative URI.
pub fn decode_uri(uri: &str) -> String {
    String::from_utf8(unescape(uri)).unwrap_or_else(|_| uri.to_owned())
}

/// Contents of a `data:` URI, or none when it is damaged.
pub fn decode_data(uri: &str) -> Option<Vec<u8>> {
    let (head, body) = uri.strip_prefix("data:")?.split_once(',')?;
    let body = unescape(body);
    if head.ends_with(";base64") { base64(&body) } else { Some(body) }
}

/// Strict like Bevy's loader: whole groups of four, with padding only at the end.
fn base64(text: &[u8]) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let body = text.strip_suffix(b"==").or_else(|| text.strip_suffix(b"=")).unwrap_or(text);
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0u32, 0);
    for c in body {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(six);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    // The bits that padding cuts off have to be zero.
    (bits & ((1 << count) - 1) == 0).then_some(out)
}

#[test]
fn data_uris_keep_every_byte() {
    assert_eq!(decode_data("data:application/octet-stream;base64,AP8Q").unwrap(), [0, 255, 16]);
    assert_eq!(decode_data("data:;base64,AP8=").unwrap(), [0, 255]);
    assert_eq!(decode_data("data:;base64,AA==").unwrap(), [0]);
    assert_eq!(decode_data("data:,%00%FFa%2").unwrap(), [0, 255, b'a', b'%', b'2']);
    assert_eq!(decode_uri("skin%20tone.png"), "skin tone.png");
    for bad in ["data:x", "data:;base64,A", "data:;base64,??", "data:;base64,AP8", "data:;base64,A===", "data:;base64,AA=A", "data:;base64,AB=="] {
        assert!(decode_data(bad).is_none(), "{bad}");
    }
}
