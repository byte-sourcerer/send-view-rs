# send-view

Move a value to another thread when that thread only needs shared access
and permission to destroy it. `SendView<T>` requires `T: Sync + SendDrop`.
The wrapper has the layout of `T` and stores no thread ID.

## Example

A batch of exclusive borrows can be moved for inspection without handing
over the power to replace the borrowed guards. The original thread still
owns the guards and unlocks both mutexes.

```rust
use send_view::SendView;
use std::{sync::Mutex, thread};

let (a, b) = (Mutex::new(17_u32), Mutex::new(25_u32));
let mut first = a.lock().unwrap();
let mut second = b.lock().unwrap();
let batch = SendView::new([&mut first, &mut second]);

let sum = thread::scope(|scope| {
    scope.spawn(move || {
        let [x, y] = batch.as_ref();
        ***x + ***y
    }).join().unwrap()
});

assert_eq!(sum, 42);
*first += 1;
```

For one ordinary shared borrow, pass `&T` directly. A view is useful when
you already own a value with a more powerful API that must stay hidden.
For example, with the default `alloc` feature the batch above can also be
a `Vec`. Its buffer is then freed by the worker.

## Access

| Operation | Requirement on the inner type |
| --- | --- |
| Construct and transfer a view | `Sync + SendDrop` |
| Borrow through `as_ref()` | Always available on a view |
| Replace via `as_mut()` or extract via `into_inner()` | `Send` |

The field stays private. There is no thread check to restore permissions
on the creator thread. Shared methods may use interior mutability. The
wrapper cannot make a thread-affine destructor safe to run elsewhere.

## Installation

```toml
[dependencies]
send-view = { git = "https://github.com/byte-sourcerer/send-view-rs", branch = "main" }
```

This experimental `no_std` library re-exports [`SendDrop`] from a pinned
[send-drop](https://github.com/byte-sourcerer/send-drop-rs) revision.
Use `send_view::SendDrop` in custom impls to ensure trait identity.
The dependency uses nightly Rust's `marker_trait_attr`. Use a nightly
toolchain for the consuming project too. No feature gate is needed in
your code to use the view.

## Verification

Run `cargo test` and `cargo test --no-default-features`. The doctests
include examples that must fail to compile. To check the thread tests
with Miri, install its nightly component and run `cargo miri test --tests`.
