//! `guard` from a `Drop` that runs while the thread is already unwinding, with the FIRST hook install in that same
//! `Drop`. LOCAL INVARIANT (`fault::guard`): `take_hook` panics from inside an unwind, a double panic that ABORTS the
//! process, so `chain_hook` skips the install while `thread::panicking()`. That can only be proven where no earlier
//! `guard` has installed the hook, because the hook is process-wide and one-shot. This file is its own test binary (one
//! test, no other test shares the process), and the test re-executes itself in a child so the fresh process is the one
//! that runs the unwinding `Drop` first.

use std::process::Command;

/// The child's marker: it ran the Drop-time `guard` first and reached the assertion.
const CHILD_ENV: &str = "DFO_GUARD_DROP_CHILD";

#[test]
fn a_first_guard_from_a_drop_during_unwinding_is_caught_not_aborted() {
    if std::env::var_os(CHILD_ENV).is_some() {
        // The child: no `guard` has run in this process yet, so this `Drop`'s `guard` is the first one AND it runs while
        // the outer panic unwinds. A `take_hook` here would abort the process (the parent would see a signal, not exit 0).
        struct FirstGuardInDrop;
        impl Drop for FirstGuardInDrop {
            fn drop(&mut self) {
                let inner = dfo_core::fault::guard(|| 1 + 1);
                assert_eq!(inner, Ok(2), "the inner guard is caught, not aborted");
            }
        }
        let outer = std::panic::catch_unwind(|| {
            let _keep = FirstGuardInDrop;
            panic!("the outer panic");
        });
        assert!(
            outer.is_err(),
            "the outer panic is caught by the test harness"
        );
        return;
    }
    // The parent: run THIS test binary again, filtered to this one test, with the marker set. A clean exit proves the
    // child did not abort; a SIGABRT/SIGSEGV shows up as a signal (status.code() is None) and fails here.
    let exe = std::env::current_exe().expect("the test binary's path");
    let output = Command::new(exe)
        .args([
            "--exact",
            "a_first_guard_from_a_drop_during_unwinding_is_caught_not_aborted",
            "--test-threads",
            "1",
            "--nocapture",
        ])
        .env(CHILD_ENV, "1")
        .output()
        .expect("the child test binary runs");
    assert!(
        output.status.success(),
        "the child exited {:?} (no code means it aborted):\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}
