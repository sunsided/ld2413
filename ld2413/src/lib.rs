//! # Hi-Link HLK-LD2413 radar driver
//!
//! A `no_std` driver for the HLK-LD2413 24 GHz FMCW radar distance module, on `embedded-io`
//! (blocking) and, behind the `async` feature, on `embedded-io-async`.
//!
//! The module is ICLegend's `XenP108Y` reference design (board marking "XEN108"): an
//! S5KM312CL radar SoC behind a PY32F403 MCU. The MCU firmware measures the distance and
//! reports it over a UART at 115200 baud, 8N1, 3.3 V. The radar chip itself is not reachable
//! from the connector.
//!
//! - [`Ld2413::read_report`] waits for the next distance report.
//! - [`Ld2413::apply`] writes the detection range, report period and offset in one
//!   configuration session.
//! - [`Ld2413::set_spectrum_mode`] switches to reports with a 512-bin magnitude spectrum, on
//!   firmware that supports it.
//! - [`frame`] encodes command frames and decodes the byte stream, without a port.
//!
//! ```
//! # use core::cell::RefCell;
//! # use ld2413_sim::{FakeDelay, FakeSerial, Ld2413Model};
//! use ld2413::{Config, Ld2413};
//! use ld2413::commands::SetMaxDistance;
//!
//! # let model = RefCell::new(Ld2413Model::new());
//! # model.borrow_mut().set_distance_mm(1234.5);
//! # let (serial, delay) = (FakeSerial::new(&model), FakeDelay::new(&model));
//! let mut radar: Ld2413<_, _> = Ld2413::new(serial, delay);
//!
//! let config = Config {
//!     max_distance: SetMaxDistance::new(3_000),
//!     ..Config::default()
//! };
//! radar.apply(&config)?;
//!
//! let report = radar.read_report()?;
//! assert_eq!(report.distance_mm, 1234.5);
//! # Ok::<(), ld2413::Error<core::convert::Infallible>>(())
//! ```
//!
//! ## Not verified on hardware
//!
//! The driver follows the Hi-Link manual V1.0 and ICLegend UM10036 Rev 1.1. It is tested
//! against the byte examples of the manuals and a behavioral model, not yet against a module.

#![deny(missing_docs)]
#![no_std]
#![forbid(unsafe_code)]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

#[cfg(feature = "async")]
pub mod asynch;
mod driver;
pub mod frame;
mod interface;
#[cfg(kani)]
mod verification;

/// The blocking driver, generated from the shared driver body.
mod blocking {
    crate::driver::define_driver!(crate::Interface, embedded_hal::delay::DelayNs, [], []);
}

pub use blocking::Ld2413;
pub use driver::{
    Config, DEFAULT_ACK_TIMEOUT_MS, DEFAULT_BUFFER, DEFAULT_REPORT_TIMEOUT_MS, Error,
};
#[cfg(feature = "async")]
pub use interface::AsyncInterface;
pub use interface::Interface;
pub use ld2413_commands as commands;
