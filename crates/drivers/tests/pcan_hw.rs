//! Manual PCAN hardware tests, all `#[ignore]`.
//!
//! Enable with `BUSGENIUS_PCAN_TESTS=1 BUSGENIUS_PCAN_RX=pcan:usb1` (bit rate from
//! `BUSGENIUS_PCAN_BITRATE`, default 250000). Tests that transmit also need
//! `BUSGENIUS_PCAN_TX`; without it they skip.
//!
//! Run: `cargo test -p busgenius-drivers --test pcan_hw -- --ignored --test-threads=1 --nocapture`

use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId};
use busgenius_drivers::{BusState, CanInterface, ChannelConfig, DriverError, PcanInterface};

struct HwEnv {
    rx: String,
    tx: Option<String>,
    bitrate: u32,
}

fn hw() -> Option<HwEnv> {
    if std::env::var("BUSGENIUS_PCAN_TESTS").as_deref() != Ok("1") {
        eprintln!("skipped: set BUSGENIUS_PCAN_TESTS=1");
        return None;
    }
    let rx = std::env::var("BUSGENIUS_PCAN_RX")
        .expect("BUSGENIUS_PCAN_RX is required when BUSGENIUS_PCAN_TESTS=1");
    let tx = std::env::var("BUSGENIUS_PCAN_TX")
        .ok()
        .filter(|s| !s.is_empty());
    let bitrate = std::env::var("BUSGENIUS_PCAN_BITRATE")
        .ok()
        .map_or(250_000, |s| {
            s.parse().expect("invalid BUSGENIUS_PCAN_BITRATE")
        });
    Some(HwEnv { rx, tx, bitrate })
}

/// Like [`hw`] but also requires a TX channel.
fn hw_tx() -> Option<(HwEnv, String)> {
    let env = hw()?;
    match env.tx.clone() {
        Some(tx) => Some((env, tx)),
        None => {
            eprintln!("skipped: BUSGENIUS_PCAN_TX not set");
            None
        }
    }
}

fn config(env: &HwEnv, listen_only: bool) -> ChannelConfig {
    ChannelConfig {
        bitrate: env.bitrate,
        listen_only,
        ..ChannelConfig::default()
    }
}

fn open(name: &str, cfg: &ChannelConfig) -> PcanInterface {
    let mut iface = PcanInterface::new(name).expect("valid channel name");
    iface.open(cfg).expect("open channel");
    iface
}

fn send_retry(iface: &mut PcanInterface, frame: &CanFrame) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match iface.send(frame) {
            Ok(()) => return,
            Err(DriverError::TxFull) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(e) => panic!("send failed: {e}"),
        }
    }
}

#[test]
#[ignore = "needs PCAN hardware"]
fn open_close_reopen() {
    let Some(env) = hw() else { return };
    let cfg = config(&env, false);
    let mut iface = open(&env.rx, &cfg);
    assert_eq!(iface.status().unwrap().state, BusState::ErrorActive);
    iface.close().unwrap();
    iface.open(&cfg).expect("reopen");
    iface.close().unwrap();
}

#[test]
#[ignore = "needs PCAN hardware and bus traffic"]
fn receives_traffic_with_monotonic_hardware_timestamps() {
    let Some(env) = hw() else { return };
    let mut iface = open(&env.rx, &config(&env, false));
    let start = Instant::now();
    let mut frames: Vec<(u64, Instant)> = Vec::new();
    while frames.len() < 10 && start.elapsed() < Duration::from_secs(2) {
        if let Some(f) = iface.recv(Duration::from_millis(100)).unwrap() {
            frames.push((f.timestamp_us(), Instant::now()));
        }
    }
    assert!(
        frames.len() >= 10,
        "expected at least 10 frames within 2 s, got {}",
        frames.len()
    );
    for pair in frames.windows(2) {
        assert!(pair[0].0 <= pair[1].0, "timestamps went backwards");
    }
    let (first_ts, first_at) = frames[0];
    let (last_ts, last_at) = frames[frames.len() - 1];
    let hw_us = i128::from(last_ts - first_ts);
    let wall_us = i128::try_from(last_at.duration_since(first_at).as_micros()).unwrap();
    assert!(
        (hw_us - wall_us).abs() <= 50_000,
        "hardware span {hw_us} us vs wall clock {wall_us} us differ by more than 50 ms"
    );
}

#[test]
#[ignore = "needs PCAN hardware"]
fn zero_timeout_returns_immediately() {
    let Some(env) = hw() else { return };
    let mut iface = open(&env.rx, &config(&env, true));
    let start = Instant::now();
    for _ in 0..1000 {
        iface.recv(Duration::ZERO).unwrap();
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(100),
        "1000 zero-timeout recv took {elapsed:?}"
    );
}

#[test]
#[ignore = "needs PCAN hardware and a silent bus"]
fn timeout_is_respected_on_a_silent_bus() {
    let Some(env) = hw() else { return };
    let mut iface = open(&env.rx, &config(&env, true));
    let start = Instant::now();
    let got = iface.recv(Duration::from_millis(50)).unwrap();
    let elapsed = start.elapsed();
    if got.is_some() {
        eprintln!("skipped: bus is not silent (a frame arrived)");
        return;
    }
    assert!(
        (Duration::from_millis(40)..=Duration::from_millis(150)).contains(&elapsed),
        "recv(50 ms) returned after {elapsed:?}"
    );
}

#[test]
#[ignore = "needs PCAN hardware and bus traffic"]
fn listen_only_still_receives() {
    let Some(env) = hw() else { return };
    let mut iface = open(&env.rx, &config(&env, true));
    let start = Instant::now();
    let mut received = 0;
    while received < 5 && start.elapsed() < Duration::from_secs(2) {
        if iface.recv(Duration::from_millis(100)).unwrap().is_some() {
            received += 1;
        }
    }
    assert!(received >= 5, "only {received} frames in listen-only mode");
    let frame = CanFrame::classic(CanId::standard(0x123).unwrap(), &[1]).unwrap();
    assert_eq!(iface.send(&frame), Err(DriverError::ListenOnly));
}

#[test]
#[ignore = "needs PCAN hardware"]
fn second_open_of_the_same_channel_fails_clearly() {
    let Some(env) = hw() else { return };
    let cfg = config(&env, false);
    let _first = open(&env.rx, &cfg);
    let mut second = PcanInterface::new(&env.rx).unwrap();
    match second.open(&cfg) {
        Err(DriverError::Pcan { text, .. }) => assert!(!text.is_empty(), "empty error text"),
        other => panic!("expected Err(Pcan {{ .. }}), got {other:?}"),
    }
}

#[test]
#[ignore = "needs the PEAK DLL"]
fn missing_channel_fails_clearly() {
    let Some(env) = hw() else { return };
    let mut iface = PcanInterface::new("pcan:usb16").unwrap();
    match iface.open(&config(&env, false)) {
        Err(DriverError::Pcan { .. }) => {}
        Ok(()) => panic!("pcan:usb16 opened: the assumption that it is absent is broken"),
        other => panic!("expected Err(Pcan {{ .. }}), got {other:?}"),
    }
}

#[test]
#[ignore = "needs two linked PCAN channels"]
fn round_trip_between_two_channels() {
    let Some((env, tx_name)) = hw_tx() else {
        return;
    };
    let mut rx = open(&env.rx, &config(&env, false));
    let mut tx = open(&tx_name, &config(&env, false));
    let sent: Vec<CanFrame> = (0..1000u32)
        .map(|i| {
            let id = if i % 2 == 0 {
                CanId::standard((i % 0x7FF) as u16).unwrap()
            } else {
                CanId::extended(0x1000_0000 + i).unwrap()
            };
            let data = [i as u8, (i >> 8) as u8, 0xA5, 0x5A, i as u8];
            CanFrame::classic(id, &data[..(i % 6) as usize]).unwrap()
        })
        .collect();
    let mut received: Vec<CanFrame> = Vec::new();
    for chunk in sent.chunks(50) {
        for f in chunk {
            send_retry(&mut tx, f);
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        let target = received.len() + chunk.len();
        while received.len() < target && Instant::now() < deadline {
            if let Some(f) = rx.recv(Duration::from_millis(20)).unwrap() {
                received.push(f);
            }
        }
    }
    assert_eq!(received.len(), sent.len(), "frame count mismatch");
    for (i, (s, r)) in sent.iter().zip(&received).enumerate() {
        assert_eq!(s.id(), r.id(), "id mismatch at {i}");
        assert_eq!(s.data(), r.data(), "data mismatch at {i}");
        assert_eq!(s.flags(), r.flags(), "flags mismatch at {i}");
    }
}

#[test]
#[ignore = "needs two linked PCAN channels"]
fn remote_frame_round_trip() {
    let Some((env, tx_name)) = hw_tx() else {
        return;
    };
    let mut rx = open(&env.rx, &config(&env, false));
    let mut tx = open(&tx_name, &config(&env, false));
    let frame = CanFrame::remote(CanId::standard(0x321).unwrap(), 3).unwrap();
    send_retry(&mut tx, &frame);
    let deadline = Instant::now() + Duration::from_secs(2);
    let got = loop {
        if let Some(f) = rx.recv(Duration::from_millis(50)).unwrap() {
            break f;
        }
        assert!(Instant::now() < deadline, "remote frame not received");
    };
    assert!(got.is_remote());
    assert_eq!(got.dlc(), 3);
}

#[test]
#[ignore = "needs two PCAN channels alone on the bus"]
fn listen_only_does_not_acknowledge() {
    let Some((env, tx_name)) = hw_tx() else {
        return;
    };
    let _rx = open(&env.rx, &config(&env, true));
    let mut tx = open(&tx_name, &config(&env, false));
    let frame = CanFrame::classic(CanId::standard(0x100).unwrap(), &[0; 8]).unwrap();
    let mut accepted = 0;
    for _ in 0..100 {
        // Errors are expected once the transmitter goes passive or bus-off.
        if tx.send(&frame).is_ok() {
            accepted += 1;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    // Without a single accepted send, the state below would prove nothing.
    assert!(accepted > 0, "no frame was accepted for transmission");
    assert_ne!(
        tx.status().unwrap().state,
        BusState::ErrorActive,
        "transmitter stayed error-active: someone acknowledged its frames"
    );
}
