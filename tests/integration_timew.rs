//! Run with: `cargo test --features integration --test integration_timew -- --ignored`

#![cfg(feature = "integration")]

use std::env;
use std::process::Command;
use std::sync::Mutex;
use tempfile::tempdir;

use timewarrior_tui::timew;

// Serialize all integration tests so they don't race on TIMEWARRIORDB env var.
static LOCK: Mutex<()> = Mutex::new(());

fn with_isolated_store<F: FnOnce()>(f: F) {
    let _guard = LOCK.lock().unwrap();
    let dir = tempdir().unwrap();
    let prev = env::var_os("TIMEWARRIORDB");
    env::set_var("TIMEWARRIORDB", dir.path());
    let _ = Command::new("timew").arg(":yes").arg("--version").status();
    f();
    if let Some(v) = prev {
        env::set_var("TIMEWARRIORDB", v);
    } else {
        env::remove_var("TIMEWARRIORDB");
    }
}

#[test]
#[ignore]
fn start_then_list_shows_active_interval() {
    with_isolated_store(|| {
        timew::start(&["unit_test".into()]).unwrap();
        let intervals = timew::list(timew::Range::Day).unwrap();
        assert!(!intervals.is_empty());
        assert!(intervals.iter().any(|i| i.tags.iter().any(|t| t == "unit_test")));
        let active = intervals.iter().find(|i| i.end.is_none()).unwrap();
        assert!(active.tags.iter().any(|t| t == "unit_test"));
    });
}

#[test]
#[ignore]
fn tag_then_delete_round_trip() {
    with_isolated_store(|| {
        // Use `timew track` with explicit timestamps to avoid the same-second
        // start/stop rejection ("The end of a date range must be after the start").
        Command::new("timew")
            .args(["track", "2026-05-26T10:00:00", "-", "2026-05-26T11:00:00", "a"])
            .status()
            .unwrap();
        let intervals = timew::list(timew::Range::Day).unwrap();
        let id = intervals.iter().find(|i| i.tags.iter().any(|t| t == "a")).unwrap().id;
        timew::tag_add(id, "b").unwrap();
        let updated = timew::list(timew::Range::Day).unwrap();
        let iv = updated.iter().find(|i| i.id == id).unwrap();
        assert!(iv.tags.iter().any(|t| t == "b"));
        timew::delete(id).unwrap();
        let final_list = timew::list(timew::Range::Day).unwrap();
        assert!(!final_list.iter().any(|i| i.id == id));
    });
}
