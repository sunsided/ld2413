//! The state and protocol behavior of the modeled module.
//!
//! The model follows the Hi-Link manual V1.0 §5 and ICLegend UM10036 §5. Where the manuals
//! are silent, it makes the simplest assumption and says so:
//!
//! - It answers nothing to unknown commands, or to commands outside a session.
//! - It sends no reports during a configuration session.
//! - A value out of range gets status `1`; the setting stays.

mod frames;

use std::collections::VecDeque;

use fake_bus::Clock;

use frames::{CommandParser, ack_frame, report_frame};

/// The firmware the model behaves like.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum Firmware {
    /// Hi-Link firmware: knows `0x0072`, does not answer `0x0073`, `0x0076` and `0x0077`.
    /// Report periods 50 to 1000 ms.
    #[default]
    HiLink,
    /// ICLegend `XenP108Y` reference firmware: knows `0x0073`, `0x0076` and `0x0077`, does
    /// not answer `0x0072`. Report periods 50 to 60000 ms.
    XenP,
}

impl Firmware {
    /// Returns the largest report period this firmware accepts, in milliseconds.
    const fn max_period_ms(self) -> u16 {
        match self {
            Self::HiLink => 1_000,
            Self::XenP => 60_000,
        }
    }

    /// Returns `true` if this firmware answers the command word.
    const fn knows(self, word: u16) -> bool {
        match (self, word) {
            (Self::HiLink, 0x0073 | 0x0076 | 0x0077) | (Self::XenP, 0x0072) => false,
            (_, 0x0000 | 0x0070..=0x0077 | 0x00FE | 0x00FF) => true,
            _ => false,
        }
    }
}

/// The maximum number of bytes the model keeps unread before it drops the oldest.
const OUTPUT_LIMIT: usize = 64 * 1024;

/// The number of nanoseconds in a millisecond.
const NS_PER_MS: u64 = 1_000_000;

/// A behavioral model of the HLK-LD2413.
#[derive(Debug, Clone)]
pub struct Ld2413Model {
    /// The firmware behavior.
    firmware: Firmware,
    /// The firmware version that `0x0000` returns.
    version: [u16; 3],
    /// Splits the bytes from the host into command frames.
    parser: CommandParser,
    /// Bytes waiting for the host to read them.
    output: VecDeque<u8>,
    /// Every command word the model received in a valid frame, in order.
    commands: Vec<u16>,
    /// `true` during a configuration session.
    config_mode: bool,
    /// The minimum detection distance in millimeters.
    min_distance_mm: u16,
    /// The maximum detection distance in millimeters.
    max_distance_mm: u16,
    /// The report period in milliseconds.
    report_period_ms: u16,
    /// The distance offset in millimeters.
    offset_mm: i8,
    /// `true` while reports carry a spectrum.
    spectrum: bool,
    /// The distance of the simulated target in millimeters.
    distance_mm: f32,
    /// Nanoseconds since the last report.
    since_report_ns: u64,
}

impl Default for Ld2413Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Ld2413Model {
    /// Creates a model with Hi-Link firmware and the factory settings: 250 to 7500 mm, a
    /// report every 160 ms, firmware version 1.4.14, a target at 1000 mm.
    #[must_use]
    pub fn new() -> Self {
        Self::with_firmware(Firmware::HiLink)
    }

    /// Creates a model with the factory settings of `firmware`. XenP firmware reports every
    /// 1000 ms.
    #[must_use]
    pub fn with_firmware(firmware: Firmware) -> Self {
        Self {
            firmware,
            version: [1, 4, 14],
            parser: CommandParser::default(),
            output: VecDeque::new(),
            commands: Vec::new(),
            config_mode: false,
            min_distance_mm: 250,
            max_distance_mm: 7_500,
            report_period_ms: match firmware {
                Firmware::HiLink => 160,
                Firmware::XenP => 1_000,
            },
            offset_mm: 0,
            spectrum: false,
            distance_mm: 1_000.0,
            since_report_ns: 0,
        }
    }

    /// Sets the distance of the simulated target in millimeters.
    pub const fn set_distance_mm(&mut self, distance_mm: f32) {
        self.distance_mm = distance_mm;
    }

    /// Returns `true` during a configuration session.
    #[must_use]
    pub const fn config_mode(&self) -> bool {
        self.config_mode
    }

    /// Returns the minimum detection distance in millimeters.
    #[must_use]
    pub const fn min_distance_mm(&self) -> u16 {
        self.min_distance_mm
    }

    /// Returns the maximum detection distance in millimeters.
    #[must_use]
    pub const fn max_distance_mm(&self) -> u16 {
        self.max_distance_mm
    }

    /// Returns the report period in milliseconds.
    #[must_use]
    pub const fn report_period_ms(&self) -> u16 {
        self.report_period_ms
    }

    /// Returns the distance offset in millimeters.
    #[must_use]
    pub const fn offset_mm(&self) -> i8 {
        self.offset_mm
    }

    /// Returns `true` while reports carry a spectrum.
    #[must_use]
    pub const fn spectrum_mode(&self) -> bool {
        self.spectrum
    }

    /// Returns every command word received in a valid frame, in order.
    #[must_use]
    pub fn commands(&self) -> &[u16] {
        &self.commands
    }

    /// Queues raw bytes for the host, for example line noise.
    pub fn inject(&mut self, bytes: &[u8]) {
        self.send(bytes);
    }

    /// Returns `true` if bytes wait for the host.
    #[must_use]
    pub fn has_pending_output(&self) -> bool {
        !self.output.is_empty()
    }

    /// Moves waiting bytes into `buf` and returns how many.
    pub fn transmit(&mut self, buf: &mut [u8]) -> usize {
        let count = buf.len().min(self.output.len());

        for (slot, byte) in buf.iter_mut().zip(self.output.drain(..count)) {
            *slot = byte;
        }

        count
    }

    /// Takes bytes from the host and answers every complete command frame.
    pub fn receive(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if let Some((word, value)) = self.parser.push(byte) {
                self.commands.push(word);
                self.handle(word, &value);
            }
        }
    }

    /// Answers one command frame.
    fn handle(&mut self, word: u16, value: &[u8]) {
        if !self.firmware.knows(word) || !self.accepts_outside_session(word) {
            return;
        }

        let payload = self.execute(word, value);
        self.send(&ack_frame(word, &payload));
    }

    /// Returns `true` if the command works now: in a session, or a command that needs none.
    fn accepts_outside_session(&self, word: u16) -> bool {
        self.config_mode || matches!(word, 0x0000 | 0x00FF)
    }

    /// Runs a command and returns its ACK payload.
    fn execute(&mut self, word: u16, value: &[u8]) -> Vec<u8> {
        match word {
            0x0000 => self
                .version
                .iter()
                .flat_map(|part| part.to_le_bytes())
                .collect(),
            0x0070 => u32::from(self.report_period_ms).to_le_bytes().to_vec(),
            _ => status(self.write(word, value)),
        }
    }

    /// Runs a write command. Returns `true` on success.
    fn write(&mut self, word: u16, value: &[u8]) -> bool {
        let number = value
            .first_chunk::<2>()
            .map(|bytes| u16::from_le_bytes(*bytes));

        match (word, number) {
            (0x00FF, Some(1)) => self.config_mode = true,
            (0x00FE, None) => self.end_session(),
            (0x0071, Some(ms)) if (50..=self.firmware.max_period_ms()).contains(&ms) => {
                self.report_period_ms = ms;
            }
            (0x0072, None) => {}
            (0x0073, Some(_)) => return self.set_offset(value),
            (0x0074, Some(mm)) if (150..=10_500).contains(&mm) => self.min_distance_mm = mm,
            (0x0075, Some(mm)) if (150..=10_500).contains(&mm) => self.max_distance_mm = mm,
            (0x0076, None) => self.spectrum = false,
            (0x0077, None) => self.spectrum = true,
            _ => return false,
        }

        true
    }

    /// Sets the offset from its magnitude and sign bytes. Returns `true` on success.
    fn set_offset(&mut self, value: &[u8]) -> bool {
        let Some(&[magnitude, sign]) = value.first_chunk::<2>() else {
            return false;
        };

        let Ok(magnitude) = i8::try_from(magnitude) else {
            return false;
        };

        if magnitude > 100 || sign > 1 {
            return false;
        }

        self.offset_mm = if sign == 1 {
            magnitude.wrapping_neg()
        } else {
            magnitude
        };
        true
    }

    /// Ends the session and restarts the report timer.
    const fn end_session(&mut self) {
        self.config_mode = false;
        self.since_report_ns = 0;
    }

    /// Sends one report frame.
    fn report(&mut self) {
        let distance = self.distance_mm + f32::from(self.offset_mm);
        let frame = report_frame(distance, self.spectrum);
        self.send(&frame);
    }

    /// Queues bytes for the host, dropping the oldest beyond [`OUTPUT_LIMIT`].
    fn send(&mut self, bytes: &[u8]) {
        self.output.extend(bytes);

        let excess = self.output.len().saturating_sub(OUTPUT_LIMIT);
        self.output.drain(..excess);
    }
}

impl Clock for Ld2413Model {
    fn advance_ns(&mut self, ns: u64) {
        if self.config_mode {
            return;
        }

        let period_ns = u64::from(self.report_period_ms).saturating_mul(NS_PER_MS);
        self.since_report_ns = self.since_report_ns.saturating_add(ns);

        while self.since_report_ns >= period_ns {
            self.since_report_ns = self.since_report_ns.saturating_sub(period_ns);
            self.report();
        }
    }
}

/// Returns the status payload: `0` for success, `1` for failure.
fn status(success: bool) -> Vec<u8> {
    u16::from(!success).to_le_bytes().to_vec()
}
