//! Single-threaded WebAssembly entry points. The browser writes UTF-8 bytes
//! into the reserved input region, then reads the JSON report before reuse.
//! No foreign pointer is dereferenced in Rust.
use crate::{Error, MAX_BYTES, compare};
use std::{cell::RefCell, str};

thread_local! {
    static INPUT:RefCell<Vec<u8>>=const{ RefCell::new(Vec::new()) };
    static OUTPUT:RefCell<Vec<u8>>=const{ RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn prepare(size: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|bytes| {
        bytes.clear();
        if size > 2 * MAX_BYTES || size == 0 {
            return std::ptr::null_mut();
        }
        bytes.resize(size, 0);
        bytes.as_mut_ptr()
    })
}

fn process(bytes: &[u8], split: usize) -> Result<Vec<u8>, Error> {
    let (first, second) = bytes
        .split_at_checked(split)
        .ok_or_else(|| Error::new("Invalid input length."))?;
    let left = str::from_utf8(first).map_err(|_| Error::new("Script must be UTF-8."))?;
    let right = str::from_utf8(second).map_err(|_| Error::new("Captions must be UTF-8."))?;
    let report = compare(left, right)?;
    serde_json::to_vec(&report).map_err(|_| Error::new("Could not encode report."))
}

#[unsafe(no_mangle)]
pub extern "C" fn analyze(split: usize) -> usize {
    let result = INPUT.with_borrow(|bytes| process(bytes, split));
    OUTPUT.with_borrow_mut(|out| {
        *out = result.unwrap_or_else(|error| serde_json::to_vec(&error).expect("string error"));
        out.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn output_ptr() -> *const u8 {
    OUTPUT.with_borrow(|bytes| bytes.as_ptr())
}
