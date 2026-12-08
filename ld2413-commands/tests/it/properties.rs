//! Property tests of the command encodings and ACK decoders.

use ld2413_commands::prelude::*;
use ld2413_commands::{
    FirmwareVersion, ReadFirmwareVersion, ReadReportPeriod, SetDistanceOffset, SetMinDistance,
    Status,
};
use proptest::prelude::*;

proptest! {
    /// Test: every accepted distance encodes to its own little-endian bytes.
    #[test]
    fn min_distance_round_trips(mm in 150_u16..=10_500) {
        let command = SetMinDistance::new(mm).unwrap();
        prop_assert_eq!(u16::from_le_bytes(command.to_bits()), mm);
    }

    /// Test: the offset bytes decode back to the offset.
    #[test]
    fn distance_offset_round_trips(mm in -100_i8..=100) {
        let [magnitude, sign] = SetDistanceOffset::new(mm).unwrap().to_bits();
        let magnitude = i16::from(magnitude);
        let decoded = if sign == 1 { magnitude.wrapping_neg() } else { magnitude };
        prop_assert_eq!(decoded, i16::from(mm));
        prop_assert!(sign <= 1);
    }

    /// Test: the decoders never panic and accept any payload of at least their length.
    #[test]
    fn decoders_check_the_length(payload in proptest::collection::vec(any::<u8>(), 0..16)) {
        prop_assert_eq!(Status::try_from_bits_ref(payload.as_slice()).is_ok(), payload.len() >= 2);
        prop_assert_eq!(ReadReportPeriod::decode(&payload).is_ok(), payload.len() >= 4);
        prop_assert_eq!(ReadFirmwareVersion::decode(&payload).is_ok(), payload.len() >= 6);
    }

    /// Test: a version decodes from its three little-endian words.
    #[test]
    fn version_round_trips(major: u16, minor: u16, patch: u16) {
        let mut payload = [0_u8; 6];
        payload[..2].copy_from_slice(&major.to_le_bytes());
        payload[2..4].copy_from_slice(&minor.to_le_bytes());
        payload[4..].copy_from_slice(&patch.to_le_bytes());
        prop_assert_eq!(
            ReadFirmwareVersion::decode(&payload),
            Ok(FirmwareVersion { major, minor, patch })
        );
    }
}
