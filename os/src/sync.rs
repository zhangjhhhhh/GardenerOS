use core::cell::{RefCell, RefMut};

pub struct UPSafeCell<T>(RefCell<T>);

// Only used by this single-hart kernel with supervisor interrupts disabled in S-mode.
unsafe impl<T> Sync for UPSafeCell<T> {}

impl<T> UPSafeCell<T> {
    pub const fn new(value: T) -> Self {
        Self(RefCell::new(value))
    }

    pub fn exclusive_access(&self) -> RefMut<'_, T> {
        self.0.borrow_mut()
    }
}
