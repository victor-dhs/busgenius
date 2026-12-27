//! From the bytes of a frame to the values of its signals.

use busgenius_core::CanFrame;

use crate::{ByteOrder, Message, Signal, ValueType};

/// A signal present in a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodedSignal<'a> {
    /// Its declaration.
    pub signal: &'a Signal,
    /// `None` when it cannot be read: the frame is too short, or the declaration is unusable
    /// (see [`Signal::decodable`]).
    pub value: Option<Value<'a>>,
}

/// Value of a signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Value<'a> {
    /// What the bits hold.
    pub raw: RawValue,
    /// `raw` × factor + offset, in the unit of the signal. A float signal can hold an infinity
    /// or NaN.
    pub physical: f64,
    /// Text of the raw value, if it has one.
    pub label: Option<&'a str>,
}

/// Number held by the bits of a signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RawValue {
    /// Signed or unsigned, up to 64 bits.
    Integer(i128),
    /// 32 or 64 bits.
    Float(f64),
}

impl Message {
    /// The signals present in `frame`, in the order of the declaration.
    ///
    /// A multiplexed signal is left out when its multiplexor has another value or cannot be
    /// read. A remote frame has no signals.
    #[must_use]
    pub fn decode(&self, frame: &CanFrame) -> Vec<DecodedSignal<'_>> {
        if frame.is_remote() {
            return Vec::new();
        }
        self.signals
            .iter()
            .filter(|signal| self.is_present(signal, frame.data()))
            .map(|signal| DecodedSignal {
                signal,
                value: signal.decode(frame.data()),
            })
            .collect()
    }

    fn is_present(&self, signal: &Signal, data: &[u8]) -> bool {
        let Some(condition) = &signal.multiplexed else {
            return true;
        };
        // The multiplexor can be multiplexed too. This ends: `Database::parse` drops loops.
        let multiplexor = &self.signals[condition.multiplexor];
        let Some(RawValue::Integer(raw)) = multiplexor.raw(data) else {
            return false;
        };
        u64::try_from(raw).is_ok_and(|raw| condition.values.iter().any(|v| v.contains(&raw)))
            && self.is_present(multiplexor, data)
    }
}

impl Signal {
    /// Whether all the bits are within `bytes` bytes.
    pub(crate) fn fits(&self, bytes: u64) -> bool {
        self.first_bit()
            .checked_add(self.length)
            .is_some_and(|end| end <= bytes.saturating_mul(8))
    }

    /// Rank of the start bit in the order in which the signal fills the message. The file
    /// numbers the bits of a byte from the least significant one, but a Motorola signal goes
    /// from bit 7 down to bit 0, then on to bit 7 of the next byte.
    fn first_bit(&self) -> u64 {
        match self.byte_order {
            ByteOrder::Intel => self.start_bit,
            ByteOrder::Motorola => self.start_bit ^ 7,
        }
    }

    fn decode(&self, data: &[u8]) -> Option<Value<'_>> {
        let raw = self.raw(data)?;
        #[allow(clippy::cast_precision_loss)]
        let number = match raw {
            RawValue::Integer(raw) => raw as f64,
            RawValue::Float(raw) => raw,
        };
        let label = self
            .labels
            .iter()
            .find(|label| raw == RawValue::Integer(label.raw));
        Some(Value {
            raw,
            physical: number * self.factor + self.offset,
            label: label.map(|label| label.text.as_str()),
        })
    }

    fn raw(&self, data: &[u8]) -> Option<RawValue> {
        if !self.decodable || !self.fits(data.len() as u64) {
            return None;
        }
        let bits = self.bits(data);
        Some(match self.value_type {
            ValueType::Unsigned => RawValue::Integer(i128::from(bits)),
            #[allow(clippy::cast_possible_wrap)]
            ValueType::Signed => {
                // Moves the sign bit to the top, then back with the sign extended.
                let unused = 64 - self.length;
                RawValue::Integer(i128::from((bits << unused) as i64 >> unused))
            }
            #[allow(clippy::cast_possible_truncation)]
            ValueType::Float32 => RawValue::Float(f64::from(f32::from_bits(bits as u32))),
            ValueType::Float64 => RawValue::Float(f64::from_bits(bits)),
        })
    }

    /// The bits of the signal, which must fit in `data` and in 64 bits.
    #[allow(clippy::cast_possible_truncation)]
    fn bits(&self, data: &[u8]) -> u64 {
        let first = self.first_bit();
        (first..first + self.length).fold(0, |bits, rank| {
            let byte = u64::from(data[(rank / 8) as usize]);
            match self.byte_order {
                ByteOrder::Intel => bits | (byte >> (rank % 8) & 1) << (rank - first),
                ByteOrder::Motorola => bits << 1 | (byte >> (7 - rank % 8) & 1),
            }
        })
    }
}
