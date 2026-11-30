//! `busgenius list`: show the available interfaces.

use std::process::ExitCode;

use busgenius_drivers::{DriverError, PcanChannelInfo, PcanCondition, attached_channels};

fn condition_label(condition: PcanCondition) -> &'static str {
    match condition {
        PcanCondition::Available => "available",
        PcanCondition::Occupied => "occupied",
        PcanCondition::PcanView => "in use by PCAN-View",
        PcanCondition::Unavailable => "unavailable",
    }
}

fn format_channel(info: &PcanChannelInfo) -> String {
    format!(
        "{}  {}  ch{}  device 0x{:04X}  {}  {}",
        info.name,
        info.hardware,
        info.device_channel,
        info.device_id,
        if info.fd { "FD" } else { "classic" },
        condition_label(info.condition)
    )
}

/// Prints the virtual bus then the attached PCAN channels. Exit code 0 unless the
/// enumeration fails for a reason other than a missing driver.
pub fn run() -> anyhow::Result<ExitCode> {
    println!("virtual  built-in virtual bus");
    match attached_channels() {
        Ok(channels) if channels.is_empty() => println!("PCAN: no channel attached"),
        Ok(channels) => {
            for info in &channels {
                println!("{}", format_channel(info));
            }
        }
        Err(DriverError::Unavailable(message)) => println!("PCAN: {message}"),
        Err(error) => return Err(anyhow::Error::new(error).context("listing PCAN channels")),
    }
    Ok(ExitCode::SUCCESS)
}
