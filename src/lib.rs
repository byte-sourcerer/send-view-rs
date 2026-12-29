#![no_std]
#![deny(missing_docs)]
#![doc = include_str!("../README.md")]

pub use send_drop::SendDrop;

/// An owned value that can travel between threads for shared access and drop.
///
/// This wrapper is transparent and never locks, allocates, or switches threads.
/// Dropping it runs the ordinary destructor on the thread that drops the view.
/// Shared access may still allow interior mutation through the inner type's API.
///
/// A view cannot grant ownership or exclusive access to a non-`Send` value,
/// even on the thread that constructed it.
///
/// ```compile_fail
/// use send_view::SendView;
/// use std::sync::MutexGuard;
/// fn extract(view: SendView<&mut MutexGuard<'_, u32>>) {
///     let _inner = view.into_inner();
/// }
/// ```
///
/// ```compile_fail
/// use send_view::SendView;
/// use std::sync::MutexGuard;
/// fn replace(mut view: SendView<&mut MutexGuard<'_, u32>>) {
///     let _inner = view.as_mut();
/// }
/// ```
///
/// Even with `Sync`, the guard itself must remain on its locking thread.
///
/// ```compile_fail
/// use send_view::SendView;
/// let lock = std::sync::Mutex::new(1);
/// let _view = SendView::new(lock.lock().unwrap());
/// ```
///
/// A value that can be dropped anywhere can still lack `Sync`.
///
/// ```compile_fail
/// use send_view::SendView;
/// let _view = SendView::new(std::cell::Cell::new(1));
/// ```
#[repr(transparent)]
pub struct SendView<T>(T);

// SAFETY: The private field is only exposed by shared reference (Sync)
// unless T independently permits unrestricted transfer (Send). SendDrop
// covers destruction on the receiving thread, including unwinding.
unsafe impl<T: Sync + SendDrop> Send for SendView<T> {}

impl<T: Sync + SendDrop> SendView<T> {
    /// Wrap a value, giving up unrestricted access unless it is also `Send`.
    pub const fn new(value: T) -> Self {
        Self(value)
    }
}

impl<T> AsRef<T> for SendView<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}

impl<T: Send> AsMut<T> for SendView<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T: Send> SendView<T> {
    /// Recover the value when its ownership can travel across threads.
    pub fn into_inner(self) -> T {
        self.0
    }
}
