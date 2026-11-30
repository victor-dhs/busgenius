//! End-to-end tests of `busgenius list`.

use std::process::Command;

fn busgenius() -> Command {
    Command::new(env!("CARGO_BIN_EXE_busgenius"))
}

#[test]
fn list_always_succeeds_and_starts_with_virtual() {
    let out = busgenius().arg("list").output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    let first = stdout.lines().next().unwrap();
    assert!(first.starts_with("virtual"), "{stdout}");
    assert!(first.contains("built-in virtual bus"), "{stdout}");
    // Either channels, or one explanatory PCAN line (no DLL / no channel).
    assert!(
        stdout.lines().skip(1).any(|l| !l.trim().is_empty()),
        "{stdout}"
    );
}
