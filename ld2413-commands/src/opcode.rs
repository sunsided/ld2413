//! The command words of the LD2413 UART protocol.

/// The bit that the module sets in the command word of an ACK frame.
///
/// The ACK of command `0x0074` carries the word `0x0174`.
pub const ACK_BIT: u16 = 0x0100;

/// A command word of the LD2413 UART protocol (Hi-Link manual V1.0 §5.2, ICLegend UM10036
/// §5).
///
/// The commands marked *XenP only* are documented for the ICLegend `XenP108Y` reference
/// firmware but not in the Hi-Link manual. Firmware that lacks them does not answer, and the
/// driver reports a timeout.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u16)]
pub enum Opcode {
    /// `0x0000`: reads the firmware version.
    ReadFirmwareVersion = 0x0000,
    /// `0x0070`: reads the report period.
    ReadReportPeriod = 0x0070,
    /// `0x0071`: sets the report period.
    SetReportPeriod = 0x0071,
    /// `0x0072`: stores the current noise floor as the detection threshold (Hi-Link only).
    UpdateThreshold = 0x0072,
    /// `0x0073`: sets the distance offset (XenP only).
    SetDistanceOffset = 0x0073,
    /// `0x0074`: sets the minimum detection distance.
    SetMinDistance = 0x0074,
    /// `0x0075`: sets the maximum detection distance.
    SetMaxDistance = 0x0075,
    /// `0x0076`: switches the reports to distance only (XenP only).
    DistanceMode = 0x0076,
    /// `0x0077`: switches the reports to distance plus spectrum (XenP only).
    SpectrumMode = 0x0077,
    /// `0x00FE`: ends the configuration session.
    EndConfig = 0x00FE,
    /// `0x00FF`: starts a configuration session.
    EnableConfig = 0x00FF,
}

impl Opcode {
    /// All command words, in ascending order.
    pub const ALL: [Self; 11] = [
        Self::ReadFirmwareVersion,
        Self::ReadReportPeriod,
        Self::SetReportPeriod,
        Self::UpdateThreshold,
        Self::SetDistanceOffset,
        Self::SetMinDistance,
        Self::SetMaxDistance,
        Self::DistanceMode,
        Self::SpectrumMode,
        Self::EndConfig,
        Self::EnableConfig,
    ];

    /// Returns the command word that the host sends.
    #[must_use]
    #[expect(
        clippy::as_conversions,
        reason = "reads the discriminant of a fieldless #[repr(u16)] enum; lossless"
    )]
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// Returns the command word that the module sends in the ACK of this command.
    #[must_use]
    pub const fn ack_code(self) -> u16 {
        self.code() | ACK_BIT
    }

    /// Returns the command for a command word, or `None` for an unknown word.
    #[must_use]
    pub fn from_code(code: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|opcode| opcode.code() == code)
    }
}
