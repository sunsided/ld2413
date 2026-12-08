//! The UART frames of the LD2413: command and ACK frames, and report frames.
//!
//! ```text
//! command / ACK:  FD FC FB FA | len: u16 LE | word: u16 LE | value ... | 04 03 02 01
//! report:         F4 F3 F2 F1 | len: u16 LE | distance: f32 LE [| 512 × f32 LE] | F8 F7 F6 F5
//! ```
//!
//! `len` counts the bytes between the length field and the tail. [`encode`] builds a command
//! frame, and the [`Decoder`] splits the byte stream of the module into frames.

mod decoder;
mod report;

pub use decoder::{DecodeError, Decoder, Frame, FrameKind, MIN_BUFFER};
pub use report::{Report, Spectrum};

use hardware_commands::{BufferTooSmall, Command, Parameters};
use ld2413_commands::Opcode;

/// The header of a command or ACK frame.
pub const COMMAND_HEADER: [u8; 4] = [0xFD, 0xFC, 0xFB, 0xFA];

/// The tail of a command or ACK frame.
pub const COMMAND_TAIL: [u8; 4] = [0x04, 0x03, 0x02, 0x01];

/// The header of a report frame.
pub const REPORT_HEADER: [u8; 4] = [0xF4, 0xF3, 0xF2, 0xF1];

/// The tail of a report frame.
pub const REPORT_TAIL: [u8; 4] = [0xF8, 0xF7, 0xF6, 0xF5];

/// The bytes of a frame around its payload: header, length field and tail.
pub const FRAME_OVERHEAD: usize = 10;

/// The length of a report frame in distance mode, in bytes.
pub const DISTANCE_FRAME_LEN: usize = 14;

/// The number of bins in the spectrum of a report frame in spectrum mode.
pub const SPECTRUM_BINS: usize = 512;

/// The length of a report frame in spectrum mode, in bytes: overhead, distance and
/// [`SPECTRUM_BINS`] `f32` values.
pub const SPECTRUM_FRAME_LEN: usize = 2062;

/// The longest command frame this crate sends: overhead, command word and two value bytes.
pub const MAX_COMMAND_FRAME_LEN: usize = 14;

/// Writes the command frame of `command` to `out` and returns its length.
///
/// # Errors
///
/// Returns [`BufferTooSmall`] if `out` cannot hold the frame.
///
/// # Examples
///
/// ```
/// use ld2413::frame::encode;
/// use ld2413::commands::SetMinDistance;
///
/// let mut out = [0; 14];
/// let len = encode(&SetMinDistance::new(200).unwrap(), &mut out).unwrap();
/// assert_eq!(
///     &out[..len],
///     [0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0x74, 0x00, 0xC8, 0x00, 0x04, 0x03, 0x02, 0x01]
/// );
/// ```
pub fn encode<C>(command: &C, out: &mut [u8]) -> Result<usize, BufferTooSmall>
where
    C: Command<Opcode = Opcode> + Parameters,
{
    let value_len = command.encoded_len();
    let body_len = value_len.saturating_add(2);
    let frame_len = body_len.saturating_add(FRAME_OVERHEAD);
    let too_small = BufferTooSmall {
        needed: frame_len,
        available: out.len(),
    };
    let length_field = u16::try_from(body_len).map_err(|_| too_small)?;
    let frame = out.get_mut(..frame_len).ok_or(too_small)?;
    let (header, rest) = frame.split_at_mut(4);
    let (length, rest) = rest.split_at_mut(2);
    let (word, rest) = rest.split_at_mut(2);
    let (value, tail) = rest.split_at_mut(value_len);

    header.copy_from_slice(&COMMAND_HEADER);
    length.copy_from_slice(&length_field.to_le_bytes());
    word.copy_from_slice(&C::OPCODE.code().to_le_bytes());
    command.encode(value)?;
    tail.copy_from_slice(&COMMAND_TAIL);

    Ok(frame_len)
}
