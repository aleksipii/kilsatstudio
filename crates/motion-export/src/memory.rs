//! Keeps export memory bounded on macOS.
//!
//! resvg draws the clipped scene group into its own layer, sized to everything
//! the scene draws (up to five canvases wide), and a camera move changes that size
//! on every frame. The system allocator keeps freed blocks of those ever-changing
//! sizes, so a 1080p export grew to 1.3-1.5 GB (`docs/frame-export.md`).
//! [`ReleasingAllocator`] maps blocks of [`LARGE_BYTES`] and more directly and
//! unmaps them when freed. It changes where the pixels are stored, not the pixels.
//!
//! A binary opts in:
//!
//! ```
//! #[global_allocator]
//! static ALLOCATOR: motion_export::ReleasingAllocator = motion_export::ReleasingAllocator;
//! ```
//!
//! Other platforms use the system allocator unchanged.
use std::alloc::{GlobalAlloc, Layout, System};

/// Smallest block that is returned to the system as soon as it is freed. Smaller
/// ones are frequent and reusable, so they stay with the system allocator.
pub const LARGE_BYTES: usize = 1024 * 1024;

/// System allocator that does not cache large blocks on macOS.
pub struct ReleasingAllocator;

/// Decided from the layout alone, so allocation and release always agree. A
/// mapping is page aligned, which covers every alignment up to 4096.
#[cfg(target_os = "macos")]
fn mapped(size: usize, align: usize) -> bool {
    size >= LARGE_BYTES && align <= 4096
}

#[cfg(target_os = "macos")]
fn map(size: usize) -> *mut u8 {
    // SAFETY: a new private anonymous mapping aliases no existing memory.
    let pointer = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANON,
            -1,
            0,
        )
    };
    if pointer == libc::MAP_FAILED {
        std::ptr::null_mut()
    } else {
        pointer.cast()
    }
}

// SAFETY: every block comes either from `System` or from its own mapping, chosen
// by `mapped` on the layout the caller must pass back unchanged. Mappings are
// zero filled, page aligned and at least `size` bytes long.
#[cfg(target_os = "macos")]
unsafe impl GlobalAlloc for ReleasingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if mapped(layout.size(), layout.align()) {
            map(layout.size())
        } else {
            // SAFETY: forwarded under the caller's contract.
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if mapped(layout.size(), layout.align()) {
            map(layout.size())
        } else {
            // SAFETY: forwarded under the caller's contract.
            unsafe { System.alloc_zeroed(layout) }
        }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if mapped(layout.size(), layout.align()) {
            // SAFETY: `pointer` is the start of the mapping made for this size.
            unsafe { libc::munmap(pointer.cast(), layout.size()) };
        } else {
            // SAFETY: allocated by `System` with this layout.
            unsafe { System.dealloc(pointer, layout) }
        }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if !mapped(layout.size(), layout.align()) && !mapped(new_size, layout.align()) {
            // SAFETY: both ends of the move stay with `System`.
            return unsafe { System.realloc(pointer, layout, new_size) };
        }
        // SAFETY: `realloc`'s contract makes this a valid non-zero layout.
        let new_layout = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
        // SAFETY: `new_layout` is non-zero sized.
        let new = unsafe { self.alloc(new_layout) };
        if !new.is_null() {
            // SAFETY: distinct live blocks, both at least this long.
            unsafe { std::ptr::copy_nonoverlapping(pointer, new, layout.size().min(new_size)) };
            // SAFETY: the old block is released with its own layout.
            unsafe { self.dealloc(pointer, layout) };
        }
        new
    }
}

// SAFETY: forwards every call to `System` unchanged.
#[cfg(not(target_os = "macos"))]
unsafe impl GlobalAlloc for ReleasingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded under the caller's contract.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded under the caller's contract.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: forwarded under the caller's contract.
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: forwarded under the caller's contract.
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents_and_zeroing_survive_moves_across_the_size_boundary() {
        let layout = Layout::from_size_align(64, 8).unwrap();
        // SAFETY: every block is used within its size and released with the
        // layout it currently has.
        unsafe {
            let mut pointer = ReleasingAllocator.alloc_zeroed(layout);
            std::ptr::write_bytes(pointer, 7, 64);
            let mut size = 64;
            for new_size in [3 * LARGE_BYTES, 5 * LARGE_BYTES, 128] {
                let old = Layout::from_size_align(size, 8).unwrap();
                pointer = ReleasingAllocator.realloc(pointer, old, new_size);
                assert!(!pointer.is_null());
                assert!(std::slice::from_raw_parts(pointer, 64)
                    .iter()
                    .all(|b| *b == 7));
                size = new_size;
            }
            ReleasingAllocator.dealloc(pointer, Layout::from_size_align(size, 8).unwrap());
            let large = Layout::from_size_align(2 * LARGE_BYTES, 16).unwrap();
            let pointer = ReleasingAllocator.alloc_zeroed(large);
            assert!(std::slice::from_raw_parts(pointer, large.size())
                .iter()
                .all(|b| *b == 0));
            ReleasingAllocator.dealloc(pointer, large);
        }
    }
}
