//! Tests for the live session: virtual sources feeding the trace store, failures,
//! ended sources and closing.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId, TimestampSource};
use busgenius_drivers::{
    BusState, BusStatus, CanInterface, Capabilities, ChannelConfig, DriverError,
};
use busgenius_engine::{
    DEFAULT_TRACE_CAPACITY, LiveSession, SessionError, SourceConfig, TraceStore,
};

const WAIT: Duration = Duration::from_secs(2);

fn wait_for(deadline: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + deadline;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    condition()
}

fn new_store() -> Arc<Mutex<TraceStore>> {
    Arc::new(Mutex::new(TraceStore::new(DEFAULT_TRACE_CAPACITY)))
}

fn received(store: &Arc<Mutex<TraceStore>>) -> u64 {
    store.lock().unwrap().stats().received
}

fn virtual_source(rate: u32) -> SourceConfig {
    SourceConfig {
        interface: "virtual".into(),
        bitrate: 500_000,
        listen_only: false,
        virtual_rate_hz: rate,
    }
}

fn frame(id: u16) -> CanFrame {
    CanFrame::classic(CanId::standard(id).unwrap(), &[1]).unwrap()
}

/// A store already holding `n` frames.
fn prefilled_store(n: u16) -> Arc<Mutex<TraceStore>> {
    let store = new_store();
    let frames: Vec<_> = (0..n).map(frame).collect();
    store.lock().unwrap().push(&frames);
    store
}

type Scripted = Result<Option<CanFrame>, DriverError>;

/// Interface that replays a script, then reports timeouts.
struct ScriptedInterface {
    script: VecDeque<Scripted>,
}

impl CanInterface for ScriptedInterface {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn open(&mut self, _config: &ChannelConfig) -> Result<(), DriverError> {
        Ok(())
    }

    fn close(&mut self) -> Result<(), DriverError> {
        Ok(())
    }

    fn recv(&mut self, _timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
        match self.script.pop_front() {
            Some(item) => item,
            None => {
                thread::sleep(Duration::from_millis(1));
                Ok(None)
            }
        }
    }

    fn send(&mut self, _frame: &CanFrame) -> Result<(), DriverError> {
        Ok(())
    }

    fn status(&self) -> Result<BusStatus, DriverError> {
        Ok(BusStatus {
            state: BusState::ErrorActive,
            tec: None,
            rec: None,
        })
    }
}

#[test]
fn live_session_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<LiveSession>();
}

#[test]
fn virtual_session_feeds_the_store() {
    let store = new_store();
    let session = LiveSession::open(&[virtual_source(2_000)], Arc::clone(&store)).unwrap();

    assert!(
        wait_for(WAIT, || received(&store) >= 500),
        "received {}",
        received(&store)
    );
    assert!(wait_for(WAIT, || session.status()[0].stats.bus_state
        == Some(BusState::ErrorActive)));
    let status = session.status();
    assert_eq!(status.len(), 1);
    assert_eq!(status[0].name, "virtual");
    assert!(!status[0].ended);
    assert_eq!(status[0].tap_lost, 0);
    assert!(status[0].stats.frames_rx >= 500);
    assert_eq!(session.names(), vec!["virtual".to_owned()]);
    session.close();
}

#[test]
fn two_sources_get_distinct_channels() {
    let store = new_store();
    let session = LiveSession::open(
        &[virtual_source(2_000), virtual_source(2_000)],
        Arc::clone(&store),
    )
    .unwrap();

    let both_channels = || {
        let tail = store.lock().unwrap().tail(200);
        let has = |channel: u8| tail.rows.iter().any(|f| f.channel() == channel);
        has(0) && has(1) && tail.rows.iter().all(|f| f.channel() <= 1)
    };
    assert!(wait_for(WAIT, both_channels));
    assert_eq!(session.status().len(), 2);
    session.close();
}

#[test]
fn opening_clears_the_previous_trace() {
    let store = prefilled_store(1_000);
    // A very slow generator: the first frame comes after 1 s at the earliest.
    let session = LiveSession::open(&[virtual_source(1)], Arc::clone(&store)).unwrap();

    let stats = store.lock().unwrap().stats();
    assert!(stats.received < 1_000, "{stats:?}");
    assert!(stats.received <= 1, "{stats:?}");
    session.close();
}

#[test]
fn failed_open_leaves_the_store_untouched() {
    let store = prefilled_store(10);
    let invalid = SourceConfig {
        interface: "pcan:usb0".into(),
        ..virtual_source(2_000)
    };

    let error = LiveSession::open(&[virtual_source(2_000), invalid], Arc::clone(&store))
        .err()
        .expect("opening pcan:usb0 must fail");

    match &error {
        SessionError::Driver { interface, source } => {
            assert_eq!(interface, "pcan:usb0");
            assert_eq!(*source, DriverError::InvalidChannel("pcan:usb0".into()));
        }
        other => panic!("unexpected error {other:?}"),
    }
    assert!(error.to_string().starts_with("pcan:usb0: "), "{error}");
    // Give a leaked generator, if any, the time to show up in the store.
    thread::sleep(Duration::from_millis(100));
    assert_eq!(received(&store), 10);
}

#[test]
fn unknown_interface_names_are_refused() {
    let store = prefilled_store(10);
    let unknown = SourceConfig {
        interface: "foo:1".into(),
        ..virtual_source(2_000)
    };
    let error = LiveSession::open(&[unknown], Arc::clone(&store))
        .err()
        .unwrap();
    assert!(matches!(
        error,
        SessionError::Driver { ref interface, source: DriverError::InvalidChannel(_) }
            if interface == "foo:1"
    ));
    assert_eq!(received(&store), 10);
}

#[test]
fn zero_virtual_rate_is_refused() {
    let store = prefilled_store(10);
    let error = LiveSession::open(&[virtual_source(0)], Arc::clone(&store))
        .err()
        .unwrap();
    assert!(matches!(error, SessionError::InvalidRate(0)), "{error:?}");
    let error = LiveSession::open(&[virtual_source(1_000_001)], Arc::clone(&store))
        .err()
        .unwrap();
    assert!(
        matches!(error, SessionError::InvalidRate(1_000_001)),
        "{error:?}"
    );
    assert_eq!(received(&store), 10);
}

#[test]
fn virtual_listen_only_is_allowed() {
    let store = new_store();
    let source = SourceConfig {
        listen_only: true,
        ..virtual_source(2_000)
    };
    let session = LiveSession::open(&[source], Arc::clone(&store)).unwrap();
    assert!(wait_for(WAIT, || received(&store) >= 100));
    session.close();
}

#[test]
fn ended_source_is_reported_and_trace_kept() {
    let store = prefilled_store(10);
    let script: VecDeque<Scripted> = [
        Ok(Some(frame(0x100))),
        Ok(Some(frame(0x101))),
        Ok(Some(frame(0x102))),
        Err(DriverError::Disconnected),
    ]
    .into_iter()
    .collect();
    let interface: Box<dyn CanInterface> = Box::new(ScriptedInterface { script });
    let session = LiveSession::open_interfaces(
        vec![("scripted".into(), interface, TimestampSource::Hardware)],
        Arc::clone(&store),
    )
    .unwrap();

    assert!(wait_for(WAIT, || session.status()[0].ended));
    assert!(wait_for(WAIT, || received(&store) == 3));
    let status = session.status();
    assert_eq!(status[0].name, "scripted");
    assert_eq!(status[0].stats.frames_rx, 3);

    let started = Instant::now();
    session.close();
    assert!(started.elapsed() < WAIT, "{:?}", started.elapsed());
    assert_eq!(received(&store), 3);
    assert_eq!(store.lock().unwrap().tail(10).rows.len(), 3);
}

#[test]
fn close_keeps_the_trace() {
    let store = new_store();
    let session = LiveSession::open(&[virtual_source(2_000)], Arc::clone(&store)).unwrap();
    assert!(wait_for(WAIT, || received(&store) >= 100));

    let started = Instant::now();
    session.close();
    assert!(started.elapsed() < WAIT, "{:?}", started.elapsed());

    let after_close = received(&store);
    assert!(after_close >= 100);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(received(&store), after_close);
}

#[test]
fn dropping_the_session_stops_feeding_the_store() {
    let store = new_store();
    let session = LiveSession::open(&[virtual_source(2_000)], Arc::clone(&store)).unwrap();
    assert!(wait_for(WAIT, || received(&store) >= 100));

    drop(session);

    let after_drop = received(&store);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(received(&store), after_drop);
}

#[test]
fn frames_emitted_at_startup_always_reach_the_store() {
    // The scripted interface delivers its frames and disconnects at once: the
    // acquisition may finish before `open_interfaces` returns. Every frame must still
    // reach the store.
    for round in 0..50 {
        let store = new_store();
        let script: VecDeque<Scripted> = [
            Ok(Some(frame(0x100))),
            Ok(Some(frame(0x101))),
            Ok(Some(frame(0x102))),
            Err(DriverError::Disconnected),
        ]
        .into_iter()
        .collect();
        let interface: Box<dyn CanInterface> = Box::new(ScriptedInterface { script });
        let session = LiveSession::open_interfaces(
            vec![("scripted".into(), interface, TimestampSource::Hardware)],
            Arc::clone(&store),
        )
        .unwrap();
        assert!(
            wait_for(WAIT, || session.status()[0].ended),
            "round {round}"
        );
        session.close();
        assert_eq!(received(&store), 3, "round {round}");
    }
}
