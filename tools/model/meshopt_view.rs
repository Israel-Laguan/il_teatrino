//! Decode one `EXT_meshopt_compression` buffer view.
use crate::Result;
use meshopt::ffi;
use serde_json::Value;

pub fn decode(ext: &Value, data: &[u8], expected: usize) -> Result<Vec<u8>> {
    let number = |key: &str| ext[key].as_u64().and_then(|n| usize::try_from(n).ok()).ok_or_else(|| format!("meshopt {key} is missing"));
    let (count, stride) = (number("count")?, number("byteStride")?);
    let size = count.checked_mul(stride).filter(|&s| s == expected && s <= 1 << 30).ok_or("a meshopt view has the wrong size")?;
    let mode = ext["mode"].as_str().unwrap_or("");
    let filter = if ext["filter"].is_null() { "NONE" } else { ext["filter"].as_str().unwrap_or("") };
    // The C library asserts these instead of returning an error.
    let valid = match mode {
        "ATTRIBUTES" => stride % 4 == 0 && (4..=256).contains(&stride),
        "TRIANGLES" => matches!(stride, 2 | 4) && count % 3 == 0 && filter == "NONE",
        "INDICES" => matches!(stride, 2 | 4) && filter == "NONE",
        _ => false,
    };
    let filtered = match filter {
        "NONE" | "EXPONENTIAL" => true,
        "OCTAHEDRAL" => matches!(stride, 4 | 8),
        "QUATERNION" => stride == 8,
        _ => false,
    };
    if !valid || !filtered {
        return Err(format!("meshopt mode {mode:?} with filter {filter:?} and stride {stride} is not valid"));
    }
    // u32 storage gives the filters the alignment they need.
    let mut words = Vec::new();
    words.try_reserve_exact(size.div_ceil(4)).map_err(|_| "a meshopt view is too large")?;
    words.resize(size.div_ceil(4), 0u32);
    let out = words.as_mut_ptr().cast::<std::ffi::c_void>();
    // SAFETY: `out` holds `count * stride` bytes and the decoders check the input against its length.
    let status = unsafe {
        match mode {
            "ATTRIBUTES" => ffi::meshopt_decodeVertexBuffer(out, count, stride, data.as_ptr(), data.len()),
            "TRIANGLES" => ffi::meshopt_decodeIndexBuffer(out, count, stride, data.as_ptr(), data.len()),
            _ => ffi::meshopt_decodeIndexSequence(out, count, stride, data.as_ptr(), data.len()),
        }
    };
    if status != 0 {
        return Err("meshopt data is damaged".into());
    }
    // SAFETY: the same buffer, with the stride each filter requires checked above.
    unsafe {
        match filter {
            "OCTAHEDRAL" => ffi::meshopt_decodeFilterOct(out, count, stride),
            "QUATERNION" => ffi::meshopt_decodeFilterQuat(out, count, stride),
            "EXPONENTIAL" => ffi::meshopt_decodeFilterExp(out, count, stride),
            _ => {}
        }
    }
    let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_ne_bytes()).collect();
    bytes.truncate(size);
    Ok(bytes)
}
