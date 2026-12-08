//! The decoded payloads of ACK frames.
//!
//! The payload layout depends on the command. Write commands answer with a status word. The
//! two read commands answer with their value and **no** status word: the examples in the
//! Hi-Link manual (§5.2.1, §5.2.8) contradict its generic ACK table (table 5-4), and the
//! examples match captures from real modules.

use hardware_commands::TryFromBits;

/// A payload was too short for its command.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PayloadError {
    /// The minimum length the command needs, in bytes.
    pub expected: usize,
    /// The length that arrived, in bytes.
    pub actual: usize,
}

impl core::fmt::Display for PayloadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "ACK payload has {} bytes, the command needs at least {}",
            self.actual, self.expected
        )
    }
}

impl core::error::Error for PayloadError {}

/// Returns the first `N` bytes of the payload.
///
/// Extra bytes are ignored: the manuals were written without a module on the bench here, and
/// the parsers that ran on hardware read only the leading fields, too.
///
/// # Errors
///
/// Returns [`PayloadError`] if the payload is shorter than `N` bytes.
fn prefix<const N: usize>(payload: &[u8]) -> Result<[u8; N], PayloadError> {
    payload.first_chunk::<N>().copied().ok_or(PayloadError {
        expected: N,
        actual: payload.len(),
    })
}

/// The status word in the ACK of a write command.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Status {
    /// The module accepted the command (status word `0`).
    Success,
    /// The module rejected the command. Holds the status word (`1` in the manuals).
    Failure(u16),
}

impl Status {
    /// Returns `true` if the module accepted the command.
    #[must_use]
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }

    /// Returns the status word as the module sends it.
    #[must_use]
    pub const fn word(self) -> u16 {
        match self {
            Self::Success => 0,
            Self::Failure(word) => word,
        }
    }
}

impl TryFromBits<[u8]> for Status {
    type Error = PayloadError;

    fn try_from_bits_ref(payload: &[u8]) -> Result<Self, PayloadError> {
        let word = u16::from_le_bytes(prefix(payload)?);

        Ok(if word == 0 {
            Self::Success
        } else {
            Self::Failure(word)
        })
    }
}

/// The firmware version, the answer of
/// [`ReadFirmwareVersion`](crate::ReadFirmwareVersion).
///
/// The payload is three little-endian `u16` words: major, minor, patch. The manual example
/// `01 00 04 00 0E 00` is version 1.4.14.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct FirmwareVersion {
    /// The major version.
    pub major: u16,
    /// The minor version.
    pub minor: u16,
    /// The patch version.
    pub patch: u16,
}

impl TryFromBits<[u8]> for FirmwareVersion {
    type Error = PayloadError;

    fn try_from_bits_ref(payload: &[u8]) -> Result<Self, PayloadError> {
        let [major_lo, major_hi, minor_lo, minor_hi, patch_lo, patch_hi] = prefix::<6>(payload)?;

        Ok(Self {
            major: u16::from_le_bytes([major_lo, major_hi]),
            minor: u16::from_le_bytes([minor_lo, minor_hi]),
            patch: u16::from_le_bytes([patch_lo, patch_hi]),
        })
    }
}

impl core::fmt::Display for FirmwareVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The report period, the answer of [`ReadReportPeriod`](crate::ReadReportPeriod).
///
/// The payload is one little-endian `u32` in milliseconds.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ReportPeriod {
    /// The time between two reports, in milliseconds.
    pub millis: u32,
}

impl TryFromBits<[u8]> for ReportPeriod {
    type Error = PayloadError;

    fn try_from_bits_ref(payload: &[u8]) -> Result<Self, PayloadError> {
        Ok(Self {
            millis: u32::from_le_bytes(prefix(payload)?),
        })
    }
}
