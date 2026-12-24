//! C++ `new` and `delete` for the mesh library. The target has no C++ runtime.
use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};

/// `delete` does not pass the size, so it is stored in front of the data, which stays aligned for every C++ type.
const HEADER: usize = 16;

fn layout(size: usize) -> Layout {
    size.checked_add(HEADER).and_then(|n| Layout::from_size_align(n, HEADER).ok()).expect("a mesh is too large")
}

#[unsafe(no_mangle)]
extern "C" fn _Znwm(size: usize) -> *mut u8 {
    let layout = layout(size);
    // SAFETY: the layout is never empty, and the header fits in front of the returned data.
    unsafe {
        let start = alloc(layout);
        if start.is_null() {
            handle_alloc_error(layout);
        }
        start.cast::<usize>().write(size);
        start.add(HEADER)
    }
}

/// # Safety
/// `data` is null or comes from `_Znwm`.
#[unsafe(no_mangle)]
unsafe extern "C" fn _ZdlPv(data: *mut u8) {
    if !data.is_null() {
        // SAFETY: `_Znwm` stored the size at the start of this block.
        unsafe {
            let start = data.sub(HEADER);
            dealloc(start, layout(start.cast::<usize>().read()));
        }
    }
}
