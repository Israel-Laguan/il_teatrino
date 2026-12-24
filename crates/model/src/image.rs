//! Pixel sizes from image headers. Nothing is decoded.

pub const KTX2_MAGIC: &[u8; 12] = b"\xABKTX 20\xBB\r\n\x1A\n";

/// Width and height of a PNG, JPEG or KTX2 image.
pub fn size(data: &[u8]) -> Option<(u32, u32)> {
    let be = |i: usize| Some(u32::from_be_bytes(data.get(i..i + 4)?.try_into().ok()?));
    let le = |i: usize| Some(u32::from_le_bytes(data.get(i..i + 4)?.try_into().ok()?));
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be(16)?, be(20)?));
    }
    if data.starts_with(KTX2_MAGIC) {
        return Some((le(20)?, le(24)?));
    }
    if !data.starts_with(b"\xFF\xD8") {
        return None;
    }
    let mut i = 2;
    loop {
        // Any marker may be padded with 0xFF, and a few have no length.
        let skip = match *data.get(i..i + 2)? {
            [0xFF, 0xFF] => 1,
            [0xFF, 0x01 | 0xD0..=0xD7] => 2,
            _ => 0,
        };
        if skip > 0 {
            i += skip;
            continue;
        }
        let [0xFF, marker, a, b] = *data.get(i..i + 4)? else { return None };
        // Start of frame, except for the three other markers in the same range.
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let [h1, h2, w1, w2] = *data.get(i + 5..i + 9)? else { return None };
            return Some((u16::from_be_bytes([w1, w2]).into(), u16::from_be_bytes([h1, h2]).into()));
        }
        i += 2 + usize::from(u16::from_be_bytes([a, b]));
    }
}

#[test]
fn reads_headers_and_survives_truncation() {
    let jpeg = b"\xFF\xD8\xFF\xE0\x00\x04ab\xFF\xC0\x00\x0B\x08\x00\x10\x00\x20\x01";
    assert_eq!(size(jpeg), Some((32, 16)));
    let padded = b"\xFF\xD8\xFF\xFF\xFF\xE0\x00\x04ab\xFF\x01\xFF\xFF\xC0\x00\x0B\x08\x00\x10\x00\x20\x01";
    assert_eq!(size(padded), Some((32, 16)));
    let mut ktx = KTX2_MAGIC.to_vec();
    ktx.extend([0u32, 1, 64, 128].iter().flat_map(|v| v.to_le_bytes()));
    assert_eq!(size(&ktx), Some((64, 128)));
    for data in [jpeg.as_slice(), &ktx, b"\x89PNG\r\n\x1a\n"] {
        for end in 0..data.len().min(17) {
            assert_eq!(size(&data[..end]), None);
        }
    }
}
