//! # HLK-LD2413 behavioral model
//!
//! A host-side model of the HLK-LD2413 UART protocol, for the driver tests and doctests. It
//! parses command frames on its own (it does not reuse the driver's encoder), answers them as
//! the manuals describe, and sends periodic reports while time passes.
//!
//! - [`Ld2413Model`] holds the module state.
//! - [`FakeSerial`] is the serial port to the model: `embedded-io` `Read`, `Write` and
//!   `ReadReady`, blocking and async.
//! - [`FakeDelay`] advances the model's clock instead of waiting.
//!
//! ```
//! use core::cell::RefCell;
//! use embedded_hal::delay::DelayNs;
//! use embedded_io::{Read, ReadReady};
//! use ld2413_sim::{FakeDelay, FakeSerial, Ld2413Model};
//!
//! let model = RefCell::new(Ld2413Model::new());
//! let mut serial = FakeSerial::new(&model);
//! FakeDelay::new(&model).delay_ms(160);
//!
//! // One distance report after one report period.
//! assert!(serial.read_ready().unwrap());
//! let mut frame = [0; 14];
//! serial.read_exact(&mut frame).unwrap();
//! assert_eq!(frame[..4], [0xF4, 0xF3, 0xF2, 0xF1]);
//! ```

mod model;
mod serial;

pub use model::{Firmware, Ld2413Model};
pub use serial::FakeSerial;

/// A delay that advances the clock of an [`Ld2413Model`].
pub type FakeDelay<'a> = fake_bus::FakeDelay<'a, Ld2413Model>;
