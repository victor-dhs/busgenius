//! End-to-end tests of the `busgenius` binary.

use std::process::Command;

fn busgenius() -> Command {
    Command::new(env!("CARGO_BIN_EXE_busgenius"))
}

#[test]
fn version_flag_prints_the_version() {
    let output = busgenius().arg("--version").output().unwrap();

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn demo_runs_and_prints_a_summary() {
    let output = busgenius()
        .args(["demo", "--seconds", "1", "--rate", "500"])
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("Summary"), "{stdout}\n{stderr}");
}

#[test]
fn demo_rejects_a_zero_rate() {
    let output = busgenius().args(["demo", "--rate", "0"]).output().unwrap();

    assert!(!output.status.success());
}
