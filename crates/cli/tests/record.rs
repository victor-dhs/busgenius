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

fn run_record(extra: &[&str]) -> (std::process::Output, std::path::PathBuf, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.bglog");
    let output = busgenius()
        .args(["record", "-o"])
        .arg(&path)
        .args(extra)
        .output()
        .unwrap();
    (output, path, dir)
}

#[test]
fn interface_and_channels_are_mutually_exclusive() {
    let (output, path, _dir) = run_record(&["--interface", "pcan:usb1", "--channels", "2"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("cannot be used with"), "{stderr}");
    assert!(!path.exists());
}

#[test]
fn duplicate_interfaces_are_refused_before_opening() {
    for extra in [
        &["--interface", "pcan:usb1", "--interface", "pcan:usb1"][..],
        &[
            "--interface",
            "pcan:usb1",
            "--generate",
            "pcan:usb1",
            "--rate",
            "0",
        ][..],
    ] {
        let (output, path, _dir) = run_record(extra);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(
            stderr.contains("pcan:usb1") && stderr.contains("more than once"),
            "{stderr}"
        );
        assert!(!path.exists());
    }
}

#[test]
fn unknown_interface_kind_is_refused() {
    let (output, path, _dir) = run_record(&["--interface", "foo:1"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("expected pcan:usbN"), "{stderr}");
    assert!(!path.exists());
}

#[test]
fn invalid_pcan_name_is_refused_before_opening() {
    let (output, path, _dir) = run_record(&["--interface", "pcan:usb0"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!path.exists());
}

#[test]
fn generate_requires_an_explicit_rate() {
    let (output, path, _dir) = run_record(&["--interface", "pcan:usb1", "--generate", "pcan:usb2"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("--rate"), "{stderr}");
    assert!(!path.exists());
}

#[test]
fn rate_without_generate_is_refused_on_hardware() {
    let (output, path, _dir) = run_record(&["--interface", "pcan:usb1", "--rate", "100"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("--rate only applies with --generate"),
        "{stderr}"
    );
    assert!(!path.exists());
}

#[test]
fn zero_rate_is_refused_on_virtual_channels() {
    let (output, path, _dir) = run_record(&["--rate", "0"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("needs a hardware --generate channel"),
        "{stderr}"
    );
    assert!(!path.exists());
}

#[test]
fn virtual_record_reports_overruns_column() {
    let (output, _path, _dir) = run_record(&["--duration", "1", "--rate", "500"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("overruns 0"), "{stdout}");
}

#[test]
fn virtual_record_summary_reports_errors_and_consistent_counts() {
    let (output, _path, _dir) = run_record(&["--duration", "1", "--rate", "500"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let summaries: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("ch") && line.contains("received"))
        .collect();
    assert_eq!(summaries.len(), 2, "{stdout}");
    for line in summaries {
        assert!(line.ends_with("errors 0"), "{line}");
    }
    assert!(!stdout.contains("mismatch"), "{stdout}");
}
