//! Tauri commands: thin wiring between the UI and the engine (ADR-001, ADR-005).

use std::sync::{Mutex, MutexGuard, PoisonError};

use busgenius_drivers::{BusState, DriverError, PcanCondition, attached_channels};
use busgenius_engine::{
    DirectionFilter, FrameKinds, IdFormat, SourceConfig, TraceFilter, TraceWindow,
    VIRTUAL_INTERFACE, parse_id_list, parse_mask, trace_row,
};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::state::AppState;

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One selectable interface.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceDto {
    name: String,
    label: String,
    available: bool,
}

/// Answer of `list_interfaces`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfacesDto {
    interfaces: Vec<InterfaceDto>,
    message: Option<String>,
}

/// Lists the virtual bus and the attached PCAN channels.
#[tauri::command]
pub async fn list_interfaces() -> Result<InterfacesDto, String> {
    let mut interfaces = vec![InterfaceDto {
        name: VIRTUAL_INTERFACE.to_owned(),
        label: "virtual bus (built-in generator)".to_owned(),
        available: true,
    }];
    let mut message = None;
    match attached_channels() {
        Ok(channels) => interfaces.extend(channels.into_iter().map(|c| InterfaceDto {
            label: format!("{} ch{}", c.hardware, c.device_channel),
            available: c.condition == PcanCondition::Available,
            name: c.name,
        })),
        Err(DriverError::Unavailable(text)) => message = Some(text.to_owned()),
        Err(error) => message = Some(error.to_string()),
    }
    Ok(InterfacesDto {
        interfaces,
        message,
    })
}

/// Opens a live session on `interface`, replacing the current one on success.
#[tauri::command]
pub async fn connect(
    state: State<'_, AppState>,
    interface: String,
    bitrate: u32,
    listen_only: bool,
    virtual_rate: u32,
) -> Result<(), String> {
    let config = SourceConfig {
        interface,
        bitrate,
        listen_only,
        virtual_rate_hz: virtual_rate,
    };
    // No AppState lock is held while opening.
    let session = busgenius_engine::LiveSession::open(&[config], state.trace.clone())
        .map_err(|e| e.to_string())?;
    *lock(&state.names) = session.names();
    let old = lock(&state.session).replace(session);
    // Closed outside every lock.
    if let Some(old) = old {
        old.close();
    }
    Ok(())
}

/// Closes the current session; the trace is kept.
#[tauri::command]
pub async fn disconnect(state: State<'_, AppState>) -> Result<(), String> {
    state.close_session();
    Ok(())
}

/// Status of one source.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDto {
    name: String,
    bus_state: Option<&'static str>,
    frames_rx: f64,
    frames_per_sec: f64,
    overruns: f64,
    errors: f64,
    tap_lost: f64,
}

/// Trace counters.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceStatsDto {
    received: f64,
    evicted: f64,
    filtered: f64,
    error_frames: f64,
}

/// Answer of `session_status`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    state: &'static str,
    sources: Vec<SourceDto>,
    trace: TraceStatsDto,
}

const fn bus_state_text(state: BusState) -> &'static str {
    match state {
        BusState::ErrorActive => "error active",
        BusState::ErrorPassive => "error passive",
        BusState::BusOff => "bus-off",
        BusState::Closed => "closed",
    }
}

/// Session state, per-source counters and trace counters.
#[tauri::command(async)]
#[allow(clippy::cast_precision_loss)]
pub fn session_status(state: State<'_, AppState>) -> StatusDto {
    let statuses = lock(&state.session)
        .as_ref()
        .map(busgenius_engine::LiveSession::status);
    let connection = match &statuses {
        None => "disconnected",
        Some(sources) if sources.iter().any(|s| s.ended) => "adapterLost",
        Some(_) => "connected",
    };
    let sources = statuses
        .unwrap_or_default()
        .into_iter()
        .map(|s| SourceDto {
            name: s.name,
            // A source that ended (adapter lost) has no meaningful bus state.
            bus_state: if s.ended {
                None
            } else {
                s.stats.bus_state.map(bus_state_text)
            },
            frames_rx: s.stats.frames_rx as f64,
            frames_per_sec: s.stats.frames_per_sec,
            overruns: s.stats.driver_overruns as f64,
            errors: s.stats.errors as f64,
            tap_lost: s.tap_lost as f64,
        })
        .collect();
    let stats = lock(&state.trace).stats();
    StatusDto {
        state: connection,
        sources,
        trace: TraceStatsDto {
            received: stats.received as f64,
            evicted: stats.evicted as f64,
            filtered: stats.filtered as f64,
            error_frames: stats.error_frames as f64,
        },
    }
}

/// One formatted trace row.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowDto {
    ordinal: f64,
    time: String,
    interface: String,
    id: String,
    kind: &'static str,
    dlc: u8,
    data: String,
    direction: &'static str,
}

/// A window of the filtered trace.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceWindowDto {
    filter_generation: f64,
    first_ordinal: f64,
    end_ordinal: f64,
    start_ordinal: f64,
    truncated: bool,
    rows: Vec<RowDto>,
}

fn interface_name(names: &[String], channel: u8) -> String {
    names
        .get(usize::from(channel))
        .cloned()
        .unwrap_or_else(|| format!("ch{channel}"))
}

#[allow(clippy::cast_precision_loss)]
fn window_dto(window: &TraceWindow, names: &[String]) -> TraceWindowDto {
    let rows = (window.start_ordinal..)
        .zip(&window.rows)
        .map(|(ordinal, frame)| {
            let row = trace_row(frame, ordinal);
            RowDto {
                ordinal: ordinal as f64,
                time: row.time,
                interface: interface_name(names, row.channel),
                id: row.id,
                kind: row.kind,
                dlc: row.dlc,
                data: row.data,
                direction: row.direction,
            }
        })
        .collect();
    TraceWindowDto {
        filter_generation: window.filter_generation as f64,
        first_ordinal: window.first_ordinal as f64,
        end_ordinal: window.end_ordinal as f64,
        start_ordinal: window.start_ordinal as f64,
        truncated: window.truncated,
        rows,
    }
}

fn to_usize(count: u64) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}

/// The last `count` rows of the filtered trace (capped by the store).
#[tauri::command(async)]
pub fn trace_tail(state: State<'_, AppState>, count: u64) -> TraceWindowDto {
    let window = lock(&state.trace).tail(to_usize(count));
    let names = lock(&state.names).clone();
    window_dto(&window, &names)
}

/// `count` rows of the filtered trace from `from_ordinal` (capped by the store).
#[tauri::command(async)]
pub fn trace_window(state: State<'_, AppState>, from_ordinal: u64, count: u64) -> TraceWindowDto {
    let window = lock(&state.trace).window(from_ordinal, to_usize(count));
    let names = lock(&state.names).clone();
    window_dto(&window, &names)
}

/// One entry of the fixed view.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixedDto {
    interface: String,
    id: String,
    kind: &'static str,
    dlc: u8,
    data: String,
    count: f64,
    period_ms: Option<f64>,
    time: String,
}

/// Last frame, count and period of every id.
#[tauri::command(async)]
#[allow(clippy::cast_precision_loss)]
pub fn fixed_view(state: State<'_, AppState>) -> Vec<FixedDto> {
    let entries = lock(&state.trace).fixed_view();
    let names = lock(&state.names).clone();
    entries
        .into_iter()
        .map(|entry| {
            let row = trace_row(&entry.last, 0);
            FixedDto {
                interface: interface_name(&names, row.channel),
                id: row.id,
                kind: row.kind,
                dlc: row.dlc,
                data: row.data,
                count: entry.count as f64,
                period_ms: entry.period_us.map(|us| us as f64 / 1000.0),
                time: row.time,
            }
        })
        .collect()
}

/// Frame kinds accepted by a filter.
#[derive(Debug, Deserialize)]
pub struct KindsArg {
    data: bool,
    remote: bool,
    error: bool,
}

/// Replaces the trace filter; on error the filter is unchanged.
#[tauri::command(async)]
pub fn set_filter(
    state: State<'_, AppState>,
    ids: String,
    mask: String,
    format: String,
    channels: Vec<u8>,
    direction: String,
    kinds: KindsArg,
) -> Result<(), String> {
    let filter = TraceFilter {
        ids: parse_id_list(&ids).map_err(|e| e.to_string())?,
        mask: parse_mask(&mask).map_err(|e| e.to_string())?,
        format: match format.as_str() {
            "standard" => IdFormat::Standard,
            "extended" => IdFormat::Extended,
            _ => IdFormat::Any,
        },
        channels,
        direction: match direction.as_str() {
            "rx" => DirectionFilter::Rx,
            "tx" => DirectionFilter::Tx,
            _ => DirectionFilter::Any,
        },
        kinds: FrameKinds {
            data: kinds.data,
            remote: kinds.remote,
            error: kinds.error,
        },
    };
    lock(&state.trace).set_filter(filter);
    Ok(())
}
