//! # Hi-Link HLK-LD2413 commands
//!
//! Typed commands and ACK payloads of the HLK-LD2413 24 GHz FMCW radar module. The module is
//! ICLegend's `XenP108Y` reference design: an S5KM312CL radar SoC behind a PY32F403 MCU, which
//! talks to the host over a UART at 115200 baud, 8N1.
//!
//! - [`Opcode`] lists the command words.
//! - One type per command ([`SetMinDistance`], [`ReadFirmwareVersion`], ...) implements
//!   [`Command`](prelude::Command), [`ToBits`](prelude::ToBits) for its value bytes and
//!   [`Query`](prelude::Query) for its ACK payload.
//! - [`Status`], [`FirmwareVersion`] and [`ReportPeriod`] are the decoded ACK payloads.
//!
//! The frame around a command (`FD FC FB FA`, length, tail `04 03 02 01`) belongs to the
//! transport. The `ld2413` driver crate adds it.
//!
//! ```
//! use ld2413_commands::prelude::*;
//! use ld2413_commands::{Opcode, ReadReportPeriod, ReportPeriod, SetMinDistance};
//!
//! // Hi-Link manual §5.2.4: minimum distance 200 mm.
//! let command = SetMinDistance::new(200).unwrap();
//! assert_eq!((SetMinDistance::OPCODE.code(), command.to_bits()), (0x0074, [0xC8, 0x00]));
//!
//! // Hi-Link manual §5.2.8: the ACK payload `E8 03 00 00` is 1000 ms.
//! let period = ReadReportPeriod::decode(&[0xE8, 0x03, 0x00, 0x00]);
//! assert_eq!(period, Ok(ReportPeriod { millis: 1000 }));
//! assert_eq!(Opcode::ReadReportPeriod.ack_code(), 0x0170);
//! ```

#![deny(missing_docs)]
#![no_std]
#![forbid(unsafe_code)]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

mod command;
mod opcode;
mod response;

pub use command::{
    DistanceMode, EnableConfig, EndConfig, ReadFirmwareVersion, ReadReportPeriod,
    SetDistanceOffset, SetMaxDistance, SetMinDistance, SetReportPeriod, SpectrumMode,
    UpdateThreshold,
};
pub use hardware_commands;
pub use opcode::{ACK_BIT, Opcode};
pub use response::{FirmwareVersion, PayloadError, ReportPeriod, Status};

/// Exports the command traits.
pub mod prelude {
    pub use hardware_commands::{Command, Parameters, Query, ToBits, TryFromBits};
}
