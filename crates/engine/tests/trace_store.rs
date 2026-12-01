//! Tests for the trace store: ordinals, eviction, windows, fixed view.

use std::time::Instant;

use busgenius_core::{CanFrame, CanId};
use busgenius_engine::{
    DEFAULT_TRACE_CAPACITY, FixedKey, MAX_WINDOW_ROWS, TraceFilter, TraceStore, parse_id_list,
};

fn std_frame(id: u16, ts: u64) -> CanFrame {
    CanFrame::classic(CanId::standard(id).unwrap(), &[1, 2])
        .unwrap()
        .with_timestamp_us(ts)
}

/// `n` standard frames with id `i % 0x800` and timestamp `start_ts + i`.
fn frames(n: u64, start_ts: u64) -> Vec<CanFrame> {
    (0..n)
        .map(|i| std_frame(u16::try_from(i % 0x800).unwrap(), start_ts + i))
        .collect()
}

fn ids_filter(text: &str) -> TraceFilter {
    TraceFilter {
        ids: parse_id_list(text).unwrap(),
        ..TraceFilter::default()
    }
}

fn timestamps(rows: &[CanFrame]) -> Vec<u64> {
    rows.iter().map(CanFrame::timestamp_us).collect()
}

#[test]
fn tail_returns_the_latest_filtered_rows() {
    let mut store = TraceStore::new(100);
    store.push(&frames(10, 0));
    let w = store.tail(3);
    assert_eq!((w.start_ordinal, w.end_ordinal), (7, 10));
    assert_eq!(w.first_ordinal, 0);
    assert!(!w.truncated);
    assert_eq!(timestamps(&w.rows), vec![7, 8, 9]);
}

#[test]
fn eviction_keeps_ordinals_stable() {
    let mut store = TraceStore::new(5);
    store.push(&frames(5, 0));
    let before = store.window(4, 2);
    store.push(&frames(3, 5));
    let s = store.stats();
    assert_eq!((s.received, s.evicted), (8, 3));
    let w = store.window(4, 2);
    assert_eq!((w.first_ordinal, w.end_ordinal), (3, 8));
    assert_eq!(w.start_ordinal, 4);
    assert_eq!(timestamps(&w.rows), vec![4, 5]);
    assert_eq!(w.rows[0], before.rows[0]);
}

#[test]
fn window_before_the_first_ordinal_is_truncated() {
    let mut store = TraceStore::new(5);
    store.push(&frames(8, 0));
    let w = store.window(0, 3);
    assert!(w.truncated);
    assert_eq!(w.start_ordinal, 3);
    assert_eq!(timestamps(&w.rows), vec![3, 4, 5]);
}

#[test]
fn window_beyond_the_end_is_empty() {
    let mut store = TraceStore::new(100);
    store.push(&frames(5, 0));
    let w = store.window(50, 10);
    assert!(w.rows.is_empty());
    assert_eq!(w.start_ordinal, 5);
    assert_eq!(w.end_ordinal, 5);
    assert!(!w.truncated);
}

#[test]
fn window_count_is_capped() {
    let mut store = TraceStore::new(10_000);
    store.push(&frames(1000, 0));
    assert_eq!(store.window(0, 1_000_000).rows.len(), MAX_WINDOW_ROWS);
    assert_eq!(store.tail(1_000_000).rows.len(), MAX_WINDOW_ROWS);
}

#[test]
fn zero_count_gives_empty_rows_with_ordinals() {
    let mut store = TraceStore::new(100);
    store.push(&frames(10, 0));
    let w = store.window(4, 0);
    assert!(w.rows.is_empty());
    assert_eq!((w.start_ordinal, w.end_ordinal), (4, 10));
    let t = store.tail(0);
    assert!(t.rows.is_empty());
    assert_eq!((t.start_ordinal, t.end_ordinal), (10, 10));
}

#[test]
fn zero_capacity_does_not_panic() {
    let mut store = TraceStore::new(0);
    store.push(&frames(3, 0));
    assert_eq!(store.tail(10).rows.len(), 1);
}

#[test]
fn changing_the_filter_rebuilds_the_index() {
    let mut store = TraceStore::new(100);
    store.push(&[
        std_frame(0x100, 0),
        std_frame(0x200, 1),
        std_frame(0x100, 2),
    ]);
    assert_eq!(store.tail(10).filter_generation, 0);
    store.set_filter(ids_filter("100"));
    let w = store.tail(10);
    assert_eq!(w.filter_generation, 1);
    assert_eq!((w.first_ordinal, w.end_ordinal), (0, 2));
    assert_eq!(timestamps(&w.rows), vec![0, 2]);
    store.push(&[std_frame(0x100, 3), std_frame(0x300, 4)]);
    assert_eq!(store.tail(10).end_ordinal, 3);
    assert_eq!(store.stats().filtered, 3);
}

#[test]
fn clear_empties_the_store_but_keeps_the_filter() {
    let mut store = TraceStore::new(100);
    let filter = ids_filter("100");
    store.set_filter(filter.clone());
    store.push(&[std_frame(0x100, 0), CanFrame::error(0)]);
    store.clear();
    let s = store.stats();
    assert_eq!(
        (s.received, s.evicted, s.filtered, s.error_frames),
        (0, 0, 0, 0)
    );
    assert_eq!(store.filter(), &filter);
    let w = store.tail(10);
    assert_eq!(w.filter_generation, 2);
    assert_eq!((w.first_ordinal, w.end_ordinal), (0, 0));
    assert!(store.fixed_view().is_empty());
}

#[test]
fn fixed_view_counts_and_measures_periods() {
    let mut store = TraceStore::new(100);
    store.push(&[
        std_frame(0x100, 0),
        std_frame(0x200, 5_000),
        CanFrame::error(0).with_timestamp_us(7_000),
        std_frame(0x100, 10_000),
        std_frame(0x100, 30_000),
    ]);
    let view = store.fixed_view();
    assert_eq!(view.len(), 3);
    assert_eq!(
        view[0].key,
        FixedKey::Frame {
            channel: 0,
            id: 0x100,
            extended: false
        }
    );
    assert_eq!((view[0].count, view[0].period_us), (3, Some(20_000)));
    assert_eq!(view[0].last.timestamp_us(), 30_000);
    assert_eq!((view[1].count, view[1].period_us), (1, None));
    assert_eq!(view[2].key, FixedKey::Error { channel: 0 });
    assert_eq!(view[2].count, 1);
    assert_eq!(store.stats().error_frames, 1);
}

#[test]
fn fixed_view_shares_entries_between_data_and_remote() {
    let mut store = TraceStore::new(100);
    let id = CanId::standard(0x100).unwrap();
    store.push(&[
        CanFrame::classic(id, &[1]).unwrap().with_timestamp_us(1),
        CanFrame::remote(id, 1).unwrap().with_timestamp_us(3),
    ]);
    let view = store.fixed_view();
    assert_eq!(view.len(), 1);
    assert_eq!((view[0].count, view[0].period_us), (2, Some(2)));
}

#[test]
fn fixed_view_applies_the_filter_to_the_last_frame() {
    let mut store = TraceStore::new(100);
    store.push(&[std_frame(0x100, 0), std_frame(0x200, 1)]);
    store.set_filter(ids_filter("200"));
    let view = store.fixed_view();
    assert_eq!(view.len(), 1);
    assert_eq!(view[0].last.id().raw(), 0x200);
}

#[test]
fn fixed_view_survives_eviction() {
    let mut store = TraceStore::new(2);
    store.push(&(0..5).map(|i| std_frame(0x100, i)).collect::<Vec<_>>());
    let view = store.fixed_view();
    assert_eq!(view.len(), 1);
    assert_eq!(view[0].count, 5);
}

#[test]
#[ignore = "performance, run in release"]
fn full_store_queries_are_fast() {
    let mut store = TraceStore::new(DEFAULT_TRACE_CAPACITY);
    store.push(&frames(1_000_000, 0));
    assert_eq!(store.stats().evicted, 0);

    let t = Instant::now();
    let tail = store.tail(100);
    let tail_time = t.elapsed();
    assert_eq!(tail.rows.len(), 100);

    let t = Instant::now();
    let win = store.window(500_000, 100);
    let window_time = t.elapsed();
    assert_eq!(win.rows.len(), 100);

    let t = Instant::now();
    store.set_filter(ids_filter("100-1FF"));
    let filter_time = t.elapsed();

    eprintln!("tail(100): {tail_time:?}");
    eprintln!("window(500000, 100): {window_time:?}");
    eprintln!("set_filter(100-1FF) on 1M frames: {filter_time:?}");
    assert!(tail_time.as_micros() < 2000);
    assert!(window_time.as_micros() < 2000);
    assert!(filter_time.as_millis() < 200);
}
