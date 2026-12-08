//! Values and payloads copied byte for byte from the examples in the Hi-Link manual V1.0 §5.2.

use ld2413_commands::prelude::*;
use ld2413_commands::{
    EnableConfig, EndConfig, FirmwareVersion, Opcode, PayloadError, ReadFirmwareVersion,
    ReadReportPeriod, ReportPeriod, SetDistanceOffset, SetMaxDistance, SetMinDistance,
    SetReportPeriod, Status, UpdateThreshold,
};

/// Test: the command words and value bytes of the manual examples.
#[test]
fn command_words_and_values_match_the_manual() {
    assert_eq!(EnableConfig::OPCODE.code(), 0x00FF, "enable config word");
    assert_eq!(EnableConfig.to_bits(), [0x01, 0x00], "enable config value");
    assert_eq!(EndConfig::OPCODE.code(), 0x00FE, "end config word");
    assert_eq!(
        UpdateThreshold::OPCODE.code(),
        0x0072,
        "update threshold word"
    );

    let min = SetMinDistance::new(200).unwrap();
    assert_eq!(min.to_bits(), [0xC8, 0x00], "min distance 200 mm");

    let max = SetMaxDistance::new(1000).unwrap();
    assert_eq!(max.to_bits(), [0xE8, 0x03], "max distance 1000 mm");

    let period = SetReportPeriod::new(500).unwrap();
    assert_eq!(period.to_bits(), [0xF4, 0x01], "report period 500 ms");
}

/// Test: the ACK payloads of the manual examples decode to the documented values.
#[test]
fn ack_payloads_decode() {
    let version = ReadFirmwareVersion::decode(&[0x01, 0x00, 0x04, 0x00, 0x0E, 0x00]);
    assert_eq!(
        version,
        Ok(FirmwareVersion {
            major: 1,
            minor: 4,
            patch: 14
        }),
        "version 1.4.14"
    );

    let period = ReadReportPeriod::decode(&[0xE8, 0x03, 0x00, 0x00]);
    assert_eq!(period, Ok(ReportPeriod { millis: 1000 }), "period 1000 ms");
    assert_eq!(EndConfig::decode(&[0, 0]), Ok(Status::Success), "status ok");
    assert_eq!(
        EndConfig::decode(&[1, 0]),
        Ok(Status::Failure(1)),
        "status failed"
    );
}

/// Test: a short payload is an error, not a panic; extra bytes are ignored.
#[test]
fn wrong_payload_length_is_an_error() {
    assert_eq!(
        ReadFirmwareVersion::decode(&[0x01, 0x00]),
        Err(PayloadError {
            expected: 6,
            actual: 2
        }),
        "short version payload"
    );
    assert!(EndConfig::decode(&[]).is_err(), "empty status payload");
    assert_eq!(
        EndConfig::decode(&[0, 0, 7]),
        Ok(Status::Success),
        "trailing byte"
    );
}

/// Test: the ACK word is the command word with bit 8 set.
#[test]
fn ack_codes() {
    for opcode in Opcode::ALL {
        assert_eq!(opcode.ack_code(), opcode.code() | 0x0100, "{opcode:?}");
        assert_eq!(Opcode::from_code(opcode.code()), Some(opcode), "{opcode:?}");
    }

    assert_eq!(Opcode::from_code(0x1234), None, "unknown word");
}

/// Test: the distance offset sends the magnitude, then the sign.
#[test]
fn distance_offset_encoding() {
    assert_eq!(
        SetDistanceOffset::new(5).unwrap().to_bits(),
        [5, 0],
        "+5 mm"
    );
    assert_eq!(
        SetDistanceOffset::new(-100).unwrap().to_bits(),
        [100, 1],
        "-100 mm"
    );
    assert!(SetDistanceOffset::new(101).is_none(), "out of range");
    assert!(SetDistanceOffset::new(-128).is_none(), "out of range");
}

/// Test: the documented range limits are inclusive.
#[test]
fn range_limits() {
    assert!(SetMinDistance::new(149).is_none(), "below 150 mm");
    assert!(SetMinDistance::new(150).is_some(), "150 mm");
    assert!(SetMaxDistance::new(10_500).is_some(), "10500 mm");
    assert!(SetMaxDistance::new(10_501).is_none(), "above 10500 mm");
    assert!(SetReportPeriod::new(49).is_none(), "below 50 ms");
    assert!(SetReportPeriod::new(60_000).is_some(), "60000 ms");
}
