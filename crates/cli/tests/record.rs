//! End-to-end tests of `busgenius record`.

use std::process::Command;

use busgenius_logio::LogReader;

fn busgenius() -> Command {
    Command::new(env!("CARGO_BIN_EXE_busgenius"))
}

#[test]
fn record_writes_a_log_and_reports_no_loss() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");

    let output = busgenius()
        .args(["record", "-o"])
        .arg(&path)
        .args(["--duration", "1", "--rate", "500"])
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}\n{stderr}");
    assert!(stdout.contains("lost 0"), "{stdout}");
    assert!(stdout.contains("Summary"), "{stdout}");
    let reader = LogReader::open(&path).unwrap();
    assert_eq!(reader.header().channels.len(), 2);
    assert_eq!(reader.header().channels[1].name, "virtual:1");
    assert!(reader.total_frames() > 0);
    assert_eq!(reader.total_lost(), 0);
}

#[test]
fn record_refuses_to_overwrite_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    std::fs::write(&path, b"precious").unwrap();

    let output = busgenius()
        .args(["record", "-o"])
        .arg(&path)
        .args(["--duration", "1", "--rate", "500"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(std::fs::read(&path).unwrap(), b"precious");
}

#[test]
fn record_rejects_zero_channels() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");

    let output = busgenius()
        .args(["record", "-o"])
        .arg(&path)
        .args(["--channels", "0"])
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(!path.exists());
}
