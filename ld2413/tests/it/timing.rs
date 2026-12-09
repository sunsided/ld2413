//! The driver on a line that delivers bytes at 115200 baud, timed by its delay.

use core::cell::Cell;
use core::convert::Infallible;

use ld2413::Ld2413;

/// The time one byte takes on the line at 115200 baud, 8N1, in nanoseconds.
const BYTE_NS: u64 = 86_806;

/// The host side of a line that delivers `bytes` one per [`BYTE_NS`], from time zero.
struct Line<'a> {
    /// Every byte the module sends, in order.
    bytes: Vec<u8>,
    /// The number of bytes already read.
    read: usize,
    /// The current time in nanoseconds, advanced by [`Clock`].
    now_ns: &'a Cell<u64>,
}

impl Line<'_> {
    /// Returns the next byte if it has fully arrived.
    fn next(&self) -> Option<u8> {
        let due_ns = u64::try_from(self.read)
            .ok()?
            .saturating_add(1)
            .saturating_mul(BYTE_NS);

        (due_ns <= self.now_ns.get())
            .then(|| self.bytes.get(self.read).copied())
            .flatten()
    }
}

impl embedded_io::ErrorType for Line<'_> {
    type Error = Infallible;
}

impl embedded_io::Read for Line<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Infallible> {
        let (Some(slot), Some(byte)) = (buf.first_mut(), self.next()) else {
            return Ok(0);
        };

        *slot = byte;
        self.read = self.read.saturating_add(1);
        Ok(1)
    }
}

impl embedded_io::ReadReady for Line<'_> {
    fn read_ready(&mut self) -> Result<bool, Infallible> {
        Ok(self.next().is_some())
    }
}

impl embedded_io::Write for Line<'_> {
    fn write(&mut self, buf: &[u8]) -> Result<usize, Infallible> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), Infallible> {
        Ok(())
    }
}

/// A delay that advances the shared time instead of waiting.
struct Clock<'a>(&'a Cell<u64>);

impl embedded_hal::delay::DelayNs for Clock<'_> {
    fn delay_ns(&mut self, ns: u32) {
        self.0.set(self.0.get().saturating_add(u64::from(ns)));
    }
}

/// Test: an ACK queued behind a 2062-byte spectrum frame arrives at about 181 ms, within
/// the default 200 ms ACK timeout, so the received bytes must not count as extra time.
#[test]
fn ack_behind_a_spectrum_frame_is_in_time() {
    let now_ns = Cell::new(0);
    let mut bytes = vec![0xF4, 0xF3, 0xF2, 0xF1, 0x04, 0x08];
    bytes.extend([0; 2_052]);
    bytes.extend([0xF8, 0xF7, 0xF6, 0xF5]);
    bytes.extend([
        0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0xFF, 0x01, 0x00, 0x00, 0x04, 0x03, 0x02, 0x01,
    ]);
    let line = Line {
        bytes,
        read: 0,
        now_ns: &now_ns,
    };
    let mut radar: Ld2413<_, _, 2062> = Ld2413::new(line, Clock(&now_ns));

    assert_eq!(radar.enter_config(), Ok(()), "ACK in time");
}

/// Test: a port that never goes idle still ends the wait.
#[test]
fn endless_bytes_time_out() {
    let now_ns = Cell::new(u64::MAX);
    let line = Line {
        bytes: vec![0; 100_000],
        read: 0,
        now_ns: &now_ns,
    };
    let mut radar: Ld2413<_, _> = Ld2413::new(line, Clock(&now_ns));

    assert_eq!(
        radar.read_report().map(|report| report.distance_mm),
        Err(ld2413::Error::Timeout),
        "byte budget"
    );
}
