//! A streaming decoder that splits the byte stream of the module into frames.

use super::{COMMAND_HEADER, COMMAND_TAIL, FRAME_OVERHEAD, REPORT_HEADER, REPORT_TAIL};
use super::{Report, Spectrum};

/// The smallest buffer a [`Decoder`] accepts: one distance report frame.
pub const MIN_BUFFER: usize = super::DISTANCE_FRAME_LEN;

/// The offset of the payload in a frame: after the 4-byte header and the 2-byte length.
const PAYLOAD_OFFSET: usize = 6;

/// A complete frame, borrowed from the [`Decoder`] buffer.
#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Frame<'a> {
    /// An ACK frame.
    Ack {
        /// The command word of the ACK: the command word of the command with bit 8 set.
        word: u16,
        /// The ACK payload after the command word.
        payload: &'a [u8],
    },
    /// A report frame.
    Report(Report<'a>),
}

/// A frame that the decoder discarded.
///
/// The decoder drops the bytes and looks for the next header, so an error never stops the
/// stream.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum DecodeError {
    /// The length field announces a frame longer than the buffer. Holds the length field.
    TooLong(u16),
    /// The frame does not end with the tail of its header.
    BadTail,
    /// The payload does not have the layout of its frame type: an ACK shorter than its
    /// command word, or a report that is not a whole number of `f32` values.
    BadLayout,
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TooLong(len) => write!(f, "frame length {len} exceeds the buffer"),
            Self::BadTail => f.write_str("frame tail does not match its header"),
            Self::BadLayout => f.write_str("frame payload has the wrong layout"),
        }
    }
}

impl core::error::Error for DecodeError {}

/// The two kinds of frames.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum FrameKind {
    /// A command or ACK frame (`FD FC FB FA`).
    Ack,
    /// A report frame (`F4 F3 F2 F1`).
    Report,
}

impl FrameKind {
    /// Returns the header that starts frames of this kind.
    const fn header(self) -> [u8; 4] {
        match self {
            Self::Ack => COMMAND_HEADER,
            Self::Report => REPORT_HEADER,
        }
    }

    /// Returns the tail that ends frames of this kind.
    const fn tail(self) -> [u8; 4] {
        match self {
            Self::Ack => COMMAND_TAIL,
            Self::Report => REPORT_TAIL,
        }
    }

    /// Returns the kind whose header has `byte` at `position`, given the bytes before it.
    fn continuing(prefix: &[u8], byte: u8) -> Option<Self> {
        [Self::Ack, Self::Report].into_iter().find(|kind| {
            let header = kind.header();
            header.starts_with(prefix) && header.get(prefix.len()) == Some(&byte)
        })
    }

    /// Returns `true` if a payload of `len` bytes has the layout of this kind.
    fn accepts_payload_len(self, len: usize) -> bool {
        match self {
            Self::Ack => len >= 2,
            Self::Report => len >= 4 && len.trailing_zeros() >= 2,
        }
    }
}

/// Splits a byte stream into frames, with a buffer of `N` bytes.
///
/// `N` must hold the longest frame expected: [`DISTANCE_FRAME_LEN`](super::DISTANCE_FRAME_LEN)
/// for distance mode, [`SPECTRUM_FRAME_LEN`](super::SPECTRUM_FRAME_LEN) for spectrum mode.
/// Longer frames are dropped with [`DecodeError::TooLong`].
///
/// Each byte moves it through these states:
///
/// ```mermaid
/// stateDiagram-v2
///     [*] --> Header
///     Header --> Header: byte does not continue a header
///     Header --> Length: 4 header bytes
///     Length --> Body: length fits the buffer
///     Length --> Header: too long (error)
///     Body --> Complete: tail matches
///     Body --> Header: tail or layout wrong (error)
///     Complete --> Header: next byte
/// ```
///
/// # Examples
///
/// ```
/// use ld2413::frame::{Decoder, Frame};
///
/// let mut decoder = Decoder::<64>::new();
/// let bytes = [0xF4, 0xF3, 0xF2, 0xF1, 0x04, 0x00, 0xFD, 0x3B, 0xFE, 0x44, 0xF8, 0xF7, 0xF6, 0xF5];
/// for byte in bytes {
///     decoder.push(byte).unwrap();
/// }
///
/// let Some(Frame::Report(report)) = decoder.frame() else { panic!("no report") };
/// assert!((report.distance_mm - 2033.87).abs() < 0.01);
/// ```
#[derive(Debug, Clone)]
pub struct Decoder<const N: usize> {
    /// The bytes of the current frame. Only `buf[..fill]` is valid.
    buf: [u8; N],
    /// The number of valid bytes in `buf`. Never more than `N`.
    fill: usize,
    /// The kind of the current frame, once its header is complete.
    kind: Option<FrameKind>,
    /// The total frame length, once the length field is complete. Never more than `N`.
    total: Option<usize>,
    /// `true` while `buf` holds a complete, valid frame.
    complete: bool,
}

impl<const N: usize> Default for Decoder<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Decoder<N> {
    /// Creates an empty decoder.
    ///
    /// `N` must be at least [`MIN_BUFFER`]; a smaller `N` fails to compile.
    #[must_use]
    pub const fn new() -> Self {
        const { assert!(N >= MIN_BUFFER, "the decoder needs at least 14 bytes") };

        Self {
            buf: [0; N],
            fill: 0,
            kind: None,
            total: None,
            complete: false,
        }
    }

    /// Adds one byte of the stream.
    ///
    /// Returns the kind of the frame that this byte completes, or `None` if no frame is
    /// complete yet. [`frame`](Self::frame) then returns the frame until the next call.
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError`] if this byte shows that the current frame is invalid. The
    /// decoder has then dropped the frame and looks for the next header.
    pub fn push(&mut self, byte: u8) -> Result<Option<FrameKind>, DecodeError> {
        if self.complete {
            self.reset();
        }

        match self.kind {
            None => {
                self.push_header_byte(byte);
                Ok(None)
            }
            Some(kind) => self.push_body_byte(kind, byte),
        }
    }

    /// Returns the complete frame, or `None` if the last byte did not complete one.
    #[must_use]
    pub fn frame(&self) -> Option<Frame<'_>> {
        if !self.complete {
            return None;
        }

        let payload = self.payload()?;

        match self.kind? {
            FrameKind::Ack => {
                let (word, payload) = payload.split_first_chunk::<2>()?;
                Some(Frame::Ack {
                    word: u16::from_le_bytes(*word),
                    payload,
                })
            }
            FrameKind::Report => {
                let (distance, spectrum) = payload.split_first_chunk::<4>()?;
                Some(Frame::Report(Report {
                    distance_mm: f32::from_le_bytes(*distance),
                    spectrum: (!spectrum.is_empty())
                        .then(|| Spectrum::new(spectrum))
                        .flatten(),
                }))
            }
        }
    }

    /// Drops the current frame and waits for the next header.
    pub fn reset(&mut self) {
        self.fill = 0;
        self.kind = None;
        self.total = None;
        self.complete = false;
    }

    /// Returns the payload of the complete frame.
    fn payload(&self) -> Option<&[u8]> {
        let end = self.fill.checked_sub(4)?;
        self.buf.get(PAYLOAD_OFFSET..end)
    }

    /// Adds a byte while the header is incomplete, and restarts on a byte that does not fit.
    fn push_header_byte(&mut self, byte: u8) {
        let prefix = self.buf.get(..self.fill).unwrap_or_default();

        if let Some(kind) = FrameKind::continuing(prefix, byte) {
            self.store(byte);
            if self.fill == 4 {
                self.kind = Some(kind);
            }

            return;
        }

        self.reset();
        if FrameKind::continuing(&[], byte).is_some() {
            self.store(byte);
        }
    }

    /// Adds a byte after the header: length field, payload or tail.
    fn push_body_byte(
        &mut self,
        kind: FrameKind,
        byte: u8,
    ) -> Result<Option<FrameKind>, DecodeError> {
        self.store(byte);

        let total = match self.total {
            Some(total) => total,
            None if self.fill == PAYLOAD_OFFSET => {
                self.accept_length(kind)?;
                return Ok(None);
            }
            None => return Ok(None),
        };

        if self.fill < total {
            return Ok(None);
        }

        self.finish(kind)
    }

    /// Reads the length field and checks it against the buffer and the frame kind.
    fn accept_length(&mut self, kind: FrameKind) -> Result<(), DecodeError> {
        let field = self
            .buf
            .get(4..PAYLOAD_OFFSET)
            .and_then(|bytes| bytes.first_chunk::<2>())
            .map_or(0, |bytes| u16::from_le_bytes(*bytes));
        let total = usize::from(field).saturating_add(FRAME_OVERHEAD);

        if total > N {
            self.reset();
            return Err(DecodeError::TooLong(field));
        }

        if !kind.accepts_payload_len(usize::from(field)) {
            self.reset();
            return Err(DecodeError::BadLayout);
        }

        self.total = Some(total);
        Ok(())
    }

    /// Checks the tail of a frame whose last byte arrived.
    ///
    /// shortcut: a bad tail drops the whole buffer, so a frame that starts inside a truncated
    /// one is lost too (the driver then times out on that ACK). Rescan the buffer for a header
    /// if captures show truncated frames.
    fn finish(&mut self, kind: FrameKind) -> Result<Option<FrameKind>, DecodeError> {
        let tail = self
            .fill
            .checked_sub(4)
            .and_then(|start| self.buf.get(start..self.fill));

        if tail != Some(kind.tail().as_slice()) {
            self.reset();
            return Err(DecodeError::BadTail);
        }

        self.complete = true;
        Ok(Some(kind))
    }

    /// Appends a byte to the buffer. Does nothing if the buffer is full, which the length
    /// check in [`accept_length`](Self::accept_length) rules out.
    fn store(&mut self, byte: u8) {
        if let Some(slot) = self.buf.get_mut(self.fill) {
            *slot = byte;
            self.fill = self.fill.saturating_add(1);
        }
    }
}
