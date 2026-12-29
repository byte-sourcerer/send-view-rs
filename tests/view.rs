use send_view::{SendDrop, SendView};
use std::marker::PhantomData;
use std::mem::{align_of, size_of};
use std::sync::{Mutex, MutexGuard};
use std::thread::{self, ThreadId};

// The witness makes this type !Send + Sync without holding an actual lock.
struct Probe<'a> {
    drops: &'a Mutex<Vec<ThreadId>>,
    witness: PhantomData<MutexGuard<'static, ()>>,
}

// SAFETY: The only effect of destruction is a synchronized write. Neither
// the borrowed log nor the zero-sized witness needs thread-local cleanup.
unsafe impl SendDrop for Probe<'_> {}

impl Drop for Probe<'_> {
    fn drop(&mut self) {
        self.drops.lock().unwrap().push(thread::current().id());
    }
}

#[test]
fn non_send_payload_drops_once_on_receiver() {
    let drops = Mutex::new(Vec::new());
    let view = SendView::new(Probe {
        drops: &drops,
        witness: PhantomData,
    });
    let worker = thread::scope(|s| {
        s.spawn(move || {
            assert!(view.as_ref().drops.lock().unwrap().is_empty());
            drop(view);
            thread::current().id()
        })
        .join()
        .unwrap()
    });
    assert_ne!(worker, thread::current().id());
    assert_eq!(drops.into_inner().unwrap(), [worker]);
}

#[test]
fn unwinding_drops_on_receiver() {
    let drops = Mutex::new(Vec::new());
    let view = SendView::new(Probe {
        drops: &drops,
        witness: PhantomData,
    });
    let worker = thread::scope(|s| {
        let handle = s.spawn(move || {
            let _view = view;
            panic!("unwind through the view");
        });
        let id = handle.thread().id();
        assert!(handle.join().is_err());
        id
    });
    assert_eq!(drops.into_inner().unwrap(), [worker]);
}

#[cfg(feature = "alloc")]
#[test]
fn dropping_a_batch_releases_borrows_but_keeps_locks() {
    let lock = Mutex::new(7);
    let mut guard = lock.lock().unwrap();
    let batch = SendView::new(vec![&mut guard]);
    thread::scope(|s| {
        s.spawn(move || {
            assert_eq!(**batch.as_ref()[0], 7);
            drop(batch);
        });
    });
    assert!(lock.try_lock().is_err());
    *guard = 8;
    drop(guard);
    assert_eq!(*lock.lock().unwrap(), 8);
}

#[test]
fn send_payload_remains_mutable_and_extractable() {
    let mut view = SendView::new(String::from("hello"));
    view.as_mut().push('!');
    assert_eq!(view.into_inner(), "hello!");
}

#[test]
fn transparent_layout_and_auto_traits() {
    fn check<T: Send + Sync>() {}
    check::<SendView<Probe<'_>>>();
    check::<SendView<&mut MutexGuard<'_, u32>>>();
    assert_eq!(size_of::<SendView<Probe<'_>>>(), size_of::<Probe<'_>>());
    assert_eq!(align_of::<SendView<Probe<'_>>>(), align_of::<Probe<'_>>());
}
