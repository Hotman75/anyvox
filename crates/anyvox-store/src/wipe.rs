//! Overwriting secret buffers before they are freed.
//!
//! Volatile writes followed by a compiler fence, so the zeroing is not
//! optimised away. Copies made elsewhere (system, credential store) are out
//! of reach.
#![allow(unsafe_code)]

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{Ordering, compiler_fence};

/// Buffer overwritten with zeros, spare capacity included, when dropped, so
/// every exit path (errors included) wipes it.
pub(crate) struct Wiped<T: Copy + Default>(Vec<T>);

impl<T: Copy + Default> Wiped<T> {
    /// Empty buffer able to hold `capacity` items without reallocating. Size
    /// it for the whole secret: a reallocation would leave a copy behind.
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self(Vec::with_capacity(capacity))
    }
}

impl<T: Copy + Default> Deref for Wiped<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T: Copy + Default> DerefMut for Wiped<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

impl<T: Copy + Default> Drop for Wiped<T> {
    fn drop(&mut self) {
        wipe_vec(&mut self.0);
    }
}

/// Overwrites the whole allocation of `buffer` with `T::default()`, then
/// empties it.
pub(crate) fn wipe_vec<T: Copy + Default>(buffer: &mut Vec<T>) {
    if std::mem::size_of::<T>() == 0 {
        buffer.clear();
        return;
    }
    let capacity = buffer.capacity();
    let start = buffer.as_mut_ptr();
    for index in 0..capacity {
        // SAFETY: `index < capacity`, so the write stays inside the
        // allocation owned by `buffer`; `T: Copy` has no destructor, and
        // writing to spare capacity through the raw pointer is allowed.
        unsafe { start.add(index).write_volatile(T::default()) };
    }
    compiler_fence(Ordering::SeqCst);
    buffer.clear();
}

/// Overwrites and frees `text`, spare capacity included.
pub(crate) fn wipe_string(text: String) {
    wipe_vec(&mut text.into_bytes());
}

/// Overwrites `len` bytes at `start` with zeros.
///
/// # Safety
///
/// `start` must be valid for writes of `len` bytes.
pub(crate) unsafe fn wipe_raw(start: *mut u8, len: usize) {
    for index in 0..len {
        // SAFETY: the caller guarantees `start..start + len` is writable.
        unsafe { start.add(index).write_volatile(0) };
    }
    compiler_fence(Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipes_the_whole_capacity() {
        let mut buffer: Vec<u8> = Vec::with_capacity(16);
        buffer.extend_from_slice(b"secret");
        wipe_vec(&mut buffer);
        assert!(buffer.is_empty());
        assert!(buffer.capacity() >= 16);
        // SAFETY: the capacity was just initialised to zeros by `wipe_vec`.
        let spare = unsafe { std::slice::from_raw_parts(buffer.as_ptr(), buffer.capacity()) };
        assert!(spare.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn guard_derefs_to_its_vec() {
        let mut units = Wiped::<u16>::with_capacity(4);
        units.push(7);
        assert_eq!(units.as_slice(), &[7]);
    }
}
