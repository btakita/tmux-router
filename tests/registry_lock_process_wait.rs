//! The process-wide registry lock wait, tested in a process of its own.
//!
//! [`set_registry_lock_wait`] changes the bound for the whole process, so a
//! test that calls it shortens the wait of every test running beside it. Cargo
//! builds this file as a separate binary, which keeps that change away from the
//! crate's unit tests. Keep it to one test: a second one here would run
//! concurrently with the first and see its bound.

use std::sync::mpsc;
use std::time::Duration;

use tmux_router::registry::{
    DEFAULT_REGISTRY_LOCK_PURPOSE, DEFAULT_REGISTRY_LOCK_WAIT, RegistryLock, RegistryLockWait,
    RegistryLockWaitExceeded, registry_lock_wait, set_registry_lock_wait, with_registry,
};

/// The internal acquisitions tmux-router takes (here `with_registry`) are
/// bounded too, by the process-wide policy.
#[test]
fn internal_acquisitions_use_the_process_policy_bound() {
    let bound = Duration::from_millis(30);
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("sessions.json");

    assert_eq!(registry_lock_wait().bound, DEFAULT_REGISTRY_LOCK_WAIT);
    set_registry_lock_wait(RegistryLockWait::bounded(bound));

    // Hold the lock on another thread: the reentrancy check is per thread.
    let error = std::thread::scope(|scope| {
        let (locked_tx, locked_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let held = &registry;
        scope.spawn(move || {
            let _lock = RegistryLock::acquire(held).unwrap();
            locked_tx.send(()).unwrap();
            release_rx.recv().unwrap();
        });
        locked_rx.recv().unwrap();
        let error = with_registry(&registry, |_| Ok(())).unwrap_err();
        release_tx.send(()).unwrap();
        error
    });

    let exceeded = error
        .downcast_ref::<RegistryLockWaitExceeded>()
        .unwrap_or_else(|| panic!("a typed wait-exceeded error: {error:#}"));
    assert_eq!(exceeded.purpose, DEFAULT_REGISTRY_LOCK_PURPOSE);
    assert!(exceeded.waited >= bound, "{:?}", exceeded.waited);
    // An acquisition that ignored the policy would give up too, but only after
    // the default bound.
    assert!(
        exceeded.waited < DEFAULT_REGISTRY_LOCK_WAIT,
        "{:?}",
        exceeded.waited
    );
}
