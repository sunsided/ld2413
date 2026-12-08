//! One type per command: its command word, its value bytes and the type of its answer.
//!
//! Every command implements [`Command`](hardware_commands::Command) with
//! [`Opcode`], [`ToBits`](hardware_commands::ToBits) for its value bytes (an
//! empty array if it has none), and [`Query`](hardware_commands::Query) for its ACK payload.
//! [`ToBits`](hardware_commands::ToBits) to a byte array also gives
//! [`Parameters`](hardware_commands::Parameters), so a driver encodes every command the same
//! way.

use crate::{FirmwareVersion, Opcode, ReportPeriod, Status};

/// Implements [`Command`](hardware_commands::Command) and
/// [`Query`](hardware_commands::Query) for `$type`.
macro_rules! command {
    ($type:ty, $opcode:ident, $response:ty) => {
        impl ::hardware_commands::Command for $type {
            type Opcode = Opcode;
            const OPCODE: Opcode = Opcode::$opcode;
        }

        impl ::hardware_commands::Query for $type {
            type Raw = [u8];
            type Response = $response;
        }
    };
}

/// Defines a command without value bytes.
macro_rules! unit_command {
    ($(#[$meta:meta])* $type:ident, $opcode:ident, $response:ty) => {
        $(#[$meta])*
        #[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub struct $type;

        impl ::hardware_commands::ToBits for $type {
            type Target = [u8; 0];

            #[inline]
            fn to_bits(&self) -> [u8; 0] {
                []
            }
        }

        command!($type, $opcode, $response);
    };
}

/// Defines a command whose value is one little-endian `u16` in a closed range.
macro_rules! ranged_u16_command {
    ($(#[$meta:meta])* $type:ident, $opcode:ident, $min:expr, $max:expr) => {
        $(#[$meta])*
        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub struct $type(u16);

        impl $type {
            /// The smallest accepted value.
            pub const MIN: u16 = $min;
            /// The largest accepted value.
            pub const MAX: u16 = $max;

            /// Creates the command, or returns `None` if `value` is outside
            /// [`MIN`](Self::MIN)..=[`MAX`](Self::MAX).
            #[must_use]
            pub const fn new(value: u16) -> Option<Self> {
                if value >= Self::MIN && value <= Self::MAX {
                    Some(Self(value))
                } else {
                    None
                }
            }

            /// Returns the value.
            #[must_use]
            pub const fn get(self) -> u16 {
                self.0
            }
        }

        impl ::hardware_commands::ToBits for $type {
            type Target = [u8; 2];

            #[inline]
            fn to_bits(&self) -> [u8; 2] {
                self.0.to_le_bytes()
            }
        }

        command!($type, $opcode, Status);
    };
}

unit_command!(
    /// `0x0000`: reads the firmware version. Works outside a configuration session.
    ReadFirmwareVersion,
    ReadFirmwareVersion,
    FirmwareVersion
);

unit_command!(
    /// `0x0070`: reads the report period.
    ReadReportPeriod,
    ReadReportPeriod,
    ReportPeriod
);

unit_command!(
    /// `0x0072`: stores the current noise floor as the detection threshold.
    ///
    /// Point the module at open space or an absorber, let it run for about 10 s, then send
    /// this command (Hi-Link manual §4.2.2). Only the Hi-Link manual documents it.
    UpdateThreshold,
    UpdateThreshold,
    Status
);

unit_command!(
    /// `0x0076`: switches the reports to distance only (14-byte frames).
    ///
    /// *XenP only*: documented in ICLegend UM10036 §5, not in the Hi-Link manual.
    DistanceMode,
    DistanceMode,
    Status
);

unit_command!(
    /// `0x0077`: switches the reports to distance plus a 512-bin spectrum (2062-byte frames).
    ///
    /// *XenP only*: documented in ICLegend UM10036 §5, not in the Hi-Link manual. The manual
    /// gives "no value", but its example frame carries `F4 01`, which looks copied from the
    /// report period example. This crate sends no value.
    SpectrumMode,
    SpectrumMode,
    Status
);

unit_command!(
    /// `0x00FE`: ends the configuration session. The module returns to reporting.
    EndConfig,
    EndConfig,
    Status
);

/// `0x00FF`: starts a configuration session. The value is always `0x0001`.
///
/// The module ignores every other command, except [`ReadFirmwareVersion`], outside a session.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct EnableConfig;

impl hardware_commands::ToBits for EnableConfig {
    type Target = [u8; 2];

    #[inline]
    fn to_bits(&self) -> [u8; 2] {
        1_u16.to_le_bytes()
    }
}

command!(EnableConfig, EnableConfig, Status);

ranged_u16_command!(
    /// `0x0074`: sets the minimum detection distance in millimeters (150 to 10500).
    SetMinDistance,
    SetMinDistance,
    150,
    10_500
);

ranged_u16_command!(
    /// `0x0075`: sets the maximum detection distance in millimeters (150 to 10500).
    SetMaxDistance,
    SetMaxDistance,
    150,
    10_500
);

ranged_u16_command!(
    /// `0x0071`: sets the time between two reports in milliseconds (50 to 60000).
    ///
    /// The Hi-Link manual allows 50 to 1000 ms (default 160 ms), the ICLegend manual 50 to
    /// 60000 ms (default 1000 ms). Hi-Link firmware may reject values above 1000.
    SetReportPeriod,
    SetReportPeriod,
    50,
    60_000
);

/// `0x0073`: adds a fixed offset to the reported distance, in millimeters (-100 to 100).
///
/// The value is two bytes: the magnitude, then the sign (`0` positive, `1` negative).
///
/// *XenP only*: documented in ICLegend UM10036 §5, not in the Hi-Link manual.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SetDistanceOffset(i8);

impl SetDistanceOffset {
    /// The smallest accepted offset in millimeters.
    pub const MIN: i8 = -100;
    /// The largest accepted offset in millimeters.
    pub const MAX: i8 = 100;

    /// Creates the command, or returns `None` if `millimeters` is outside
    /// [`MIN`](Self::MIN)..=[`MAX`](Self::MAX).
    #[must_use]
    pub const fn new(millimeters: i8) -> Option<Self> {
        if millimeters >= Self::MIN && millimeters <= Self::MAX {
            Some(Self(millimeters))
        } else {
            None
        }
    }

    /// Returns the offset in millimeters.
    #[must_use]
    pub const fn get(self) -> i8 {
        self.0
    }
}

impl hardware_commands::ToBits for SetDistanceOffset {
    type Target = [u8; 2];

    #[inline]
    fn to_bits(&self) -> [u8; 2] {
        [self.0.unsigned_abs(), u8::from(self.0.is_negative())]
    }
}

command!(SetDistanceOffset, SetDistanceOffset, Status);
