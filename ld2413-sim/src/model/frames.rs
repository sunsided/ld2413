//! Frame parsing and building on the module side, written apart from the driver so that
//! the tests compare two implementations of the manuals.

/// The header of a command or ACK frame.
const COMMAND_HEADER: [u8; 4] = [0xFD, 0xFC, 0xFB, 0xFA];

/// The tail of a command or ACK frame.
const COMMAND_TAIL: [u8; 4] = [0x04, 0x03, 0x02, 0x01];

/// The header of a report frame.
const REPORT_HEADER: [u8; 4] = [0xF4, 0xF3, 0xF2, 0xF1];

/// The tail of a report frame.
const REPORT_TAIL: [u8; 4] = [0xF8, 0xF7, 0xF6, 0xF5];

/// The longest command body the model accepts, in bytes.
const MAX_BODY: usize = 64;

/// The number of spectrum bins in a spectrum report.
const SPECTRUM_BINS: u16 = 512;

/// The range that one spectrum bin covers in the model, in millimeters.
///
/// The manuals do not document the bin spacing. The model spreads 10.5 m over the bins.
const BIN_MM: f32 = 10_500.0 / 512.0;

/// Splits the byte stream from the host into command frames.
#[derive(Debug, Clone, Default)]
pub struct CommandParser {
    /// The bytes of the current frame.
    buf: Vec<u8>,
}

impl CommandParser {
    /// Adds one byte. Returns the command word and value of a frame that this byte completes.
    pub fn push(&mut self, byte: u8) -> Option<(u16, Vec<u8>)> {
        self.buf.push(byte);

        if !COMMAND_HEADER.starts_with(self.buf.get(..self.buf.len().min(4))?) {
            self.buf.clear();
            if byte == COMMAND_HEADER[0] {
                self.buf.push(byte);
            }

            return None;
        }

        let body_len = usize::from(u16::from_le_bytes(*self.buf.get(4..6)?.first_chunk()?));
        if !(2..=MAX_BODY).contains(&body_len) {
            self.buf.clear();
            return None;
        }

        let value_end = body_len.checked_add(6)?;
        if self.buf.len() < value_end.checked_add(4)? {
            return None;
        }

        let frame = core::mem::take(&mut self.buf);
        if frame.get(value_end..)? != COMMAND_TAIL {
            return None;
        }

        let word = u16::from_le_bytes(*frame.get(6..8)?.first_chunk()?);
        Some((word, frame.get(8..value_end)?.to_vec()))
    }
}

/// Builds the ACK frame of `word` with `payload`.
pub fn ack_frame(word: u16, payload: &[u8]) -> Vec<u8> {
    let body = [&(word | 0x0100).to_le_bytes()[..], payload].concat();
    frame(COMMAND_HEADER, &body, COMMAND_TAIL)
}

/// Builds a report frame for a target at `distance_mm`, with a spectrum if `spectrum`.
pub fn report_frame(distance_mm: f32, spectrum: bool) -> Vec<u8> {
    let mut body = distance_mm.to_le_bytes().to_vec();

    if spectrum {
        body.extend(
            (0..SPECTRUM_BINS).flat_map(|bin| bin_magnitude(bin, distance_mm).to_le_bytes()),
        );
    }

    frame(REPORT_HEADER, &body, REPORT_TAIL)
}

/// Returns the model's magnitude of spectrum bin `bin`: a peak at the bin of the target on a
/// noise floor of 1.
fn bin_magnitude(bin: u16, distance_mm: f32) -> f32 {
    let offset = f32::from(bin) - distance_mm / BIN_MM;
    1.0 + 1_000.0 / (1.0 + offset * offset)
}

/// Wraps `body` in a header, the length field and a tail.
fn frame(header: [u8; 4], body: &[u8], tail: [u8; 4]) -> Vec<u8> {
    let len = u16::try_from(body.len()).unwrap_or(u16::MAX);
    [&header[..], &len.to_le_bytes(), body, &tail].concat()
}
