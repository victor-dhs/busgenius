//! In-process virtual CAN bus for tests, CI and demos (F-CON-07).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, Direction};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};

use crate::error::DriverError;
use crate::interface::CanInterface;
use crate::types::{BusState, BusStatus, Capabilities, ChannelConfig};

type NodeId = u64;

/// A virtual CAN bus shared by any number of nodes.
///
/// A frame sent by an open node is delivered to every other open node. Cloning the bus
/// yields a handle to the same bus. Queues are unbounded: every open node must be drained
/// with `recv` or closed.
#[derive(Clone)]
pub struct VirtualBus {
    inner: Arc<BusInner>,
}

struct BusInner {
    epoch: Instant,
    next_node: AtomicU64,
    nodes: Mutex<Vec<(NodeId, Sender<CanFrame>)>>,
}

impl VirtualBus {
    /// Creates an empty bus. Timestamps count from this instant.
    #[must_use]
    pub fn new() -> Self {
        Self::with_epoch(Instant::now())
    }

    /// Creates an empty bus whose timestamps count from `epoch`.
    ///
    /// Buses built with the same epoch share one time base, so several virtual channels
    /// can be stamped against a single session t0.
    #[must_use]
    pub fn with_epoch(epoch: Instant) -> Self {
        Self {
            inner: Arc::new(BusInner {
                epoch,
                next_node: AtomicU64::new(0),
                nodes: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Creates a new, closed node on this bus.
    #[must_use]
    pub fn connect(&self) -> VirtualInterface {
        VirtualInterface {
            bus: self.clone(),
            node: self.inner.next_node.fetch_add(1, Ordering::Relaxed),
            open: None,
        }
    }

    fn nodes(&self) -> MutexGuard<'_, Vec<(NodeId, Sender<CanFrame>)>> {
        self.inner
            .nodes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn now_us(&self) -> u64 {
        u64::try_from(self.inner.epoch.elapsed().as_micros()).unwrap_or(u64::MAX)
    }

    fn register(&self, node: NodeId, sender: Sender<CanFrame>) {
        self.nodes().push((node, sender));
    }

    fn unregister(&self, node: NodeId) {
        self.nodes().retain(|(id, _)| *id != node);
    }

    /// Stamps `frame` and delivers it to every other node, plus an optional `Tx` echo.
    ///
    /// Everything happens under the node-list lock, which serialises transmissions like a
    /// real bus: receivers always see non-decreasing timestamps, even with concurrent senders.
    fn transmit(&self, from: NodeId, frame: &CanFrame, echo: Option<&Sender<CanFrame>>) {
        let nodes = self.nodes();
        let stamped = frame.with_timestamp_us(self.now_us());
        for (id, sender) in nodes.iter() {
            if *id != from {
                // A receiver dropped without unregistering is simply skipped.
                let _ = sender.send(stamped.with_direction(Direction::Rx));
            }
        }
        if let Some(echo) = echo {
            // The sender's own receiver is alive while it is open, so this cannot fail.
            let _ = echo.send(stamped.with_direction(Direction::Tx));
        }
    }
}

impl Default for VirtualBus {
    fn default() -> Self {
        Self::new()
    }
}

/// A node of a [`VirtualBus`], usable as a [`CanInterface`].
pub struct VirtualInterface {
    bus: VirtualBus,
    node: NodeId,
    open: Option<OpenNode>,
}

struct OpenNode {
    config: ChannelConfig,
    receiver: Receiver<CanFrame>,
    echo: Sender<CanFrame>,
}

impl CanInterface for VirtualInterface {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            fd: true,
            listen_only: true,
            hardware_timestamp: true,
            error_counters: false,
            bus_load: false,
        }
    }

    fn open(&mut self, config: &ChannelConfig) -> Result<(), DriverError> {
        if self.open.is_some() {
            return Err(DriverError::AlreadyOpen);
        }
        let (sender, receiver) = unbounded();
        self.bus.register(self.node, sender.clone());
        self.open = Some(OpenNode {
            config: *config,
            receiver,
            echo: sender,
        });
        Ok(())
    }

    fn close(&mut self) -> Result<(), DriverError> {
        if self.open.take().is_some() {
            self.bus.unregister(self.node);
        }
        Ok(())
    }

    fn recv(&mut self, timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
        let open = self.open.as_ref().ok_or(DriverError::NotOpen)?;
        match open.receiver.recv_timeout(timeout) {
            Ok(frame) => Ok(Some(frame)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(DriverError::Disconnected),
        }
    }

    fn send(&mut self, frame: &CanFrame) -> Result<(), DriverError> {
        let open = self.open.as_ref().ok_or(DriverError::NotOpen)?;
        if open.config.listen_only {
            return Err(DriverError::ListenOnly);
        }
        let echo = open.config.tx_echo.then_some(&open.echo);
        self.bus.transmit(self.node, frame, echo);
        Ok(())
    }

    fn status(&self) -> Result<BusStatus, DriverError> {
        let state = if self.open.is_some() {
            BusState::ErrorActive
        } else {
            BusState::Closed
        };
        Ok(BusStatus {
            state,
            tec: None,
            rec: None,
        })
    }
}

impl Drop for VirtualInterface {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
