//! Acquisition engine: reader threads, counters and a demo frame generator.

mod acquisition;
mod generator;

pub use acquisition::{Acquisition, AcquisitionStats};
pub use generator::Generator;
