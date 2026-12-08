//! Frames copied byte for byte from the examples in the Hi-Link manual V1.0 §5.

use ld2413::commands::{
    EnableConfig, EndConfig, ReadFirmwareVersion, ReadReportPeriod, SetMaxDistance, SetMinDistance,
    SetReportPeriod, UpdateThreshold,
};
use ld2413::frame::{Decoder, Frame, encode};

/// Encodes `command` and returns the frame bytes.
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test helper: a failure is the test failure"
)]
fn encoded<C>(command: &C) -> Vec<u8>
where
    C: hardware_commands::Command<Opcode = ld2413::commands::Opcode>
        + hardware_commands::Parameters,
{
    let mut out = [0; 14];
    let len = encode(command, &mut out).unwrap();
    out[..len].to_vec()
}

/// Pushes `bytes` into a fresh decoder and returns it.
#[expect(
    clippy::unwrap_used,
    reason = "test helper: a failure is the test failure"
)]
fn decode(bytes: &[u8]) -> Decoder<64> {
    let mut decoder = Decoder::new();
    for &byte in bytes {
        decoder.push(byte).unwrap();
    }

    decoder
}

/// Test: the command frames match the manual examples.
#[test]
fn command_frames_match_the_manual() {
    let cases: [(Vec<u8>, &[u8]); 8] = [
        (
            encoded(&ReadFirmwareVersion),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x02, 0x00, 0x00, 0x00, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
        (
            encoded(&EnableConfig),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0xFF, 0x00, 0x01, 0x00, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
        (
            encoded(&EndConfig),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x02, 0x00, 0xFE, 0x00, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
        (
            encoded(&SetMinDistance::new(200).unwrap()),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0x74, 0x00, 0xC8, 0x00, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
        (
            encoded(&SetMaxDistance::new(1000).unwrap()),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0x75, 0x00, 0xE8, 0x03, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
        (
            encoded(&UpdateThreshold),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x02, 0x00, 0x72, 0x00, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
        (
            encoded(&SetReportPeriod::new(500).unwrap()),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0x71, 0x00, 0xF4, 0x01, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
        (
            encoded(&ReadReportPeriod),
            &[
                0xFD, 0xFC, 0xFB, 0xFA, 0x02, 0x00, 0x70, 0x00, 0x04, 0x03, 0x02, 0x01,
            ],
        ),
    ];

    for (actual, expected) in cases {
        assert_eq!(actual, expected, "frame {expected:02X?}");
    }
}

/// Test: the ACK frames of the manual decode into command word and payload.
#[test]
fn ack_frames_decode() {
    let version = decode(&[
        0xFD, 0xFC, 0xFB, 0xFA, 0x08, 0x00, 0x00, 0x01, 0x01, 0x00, 0x04, 0x00, 0x0E, 0x00, 0x04,
        0x03, 0x02, 0x01,
    ]);
    assert_eq!(
        version.frame(),
        Some(Frame::Ack {
            word: 0x0100,
            payload: &[0x01, 0x00, 0x04, 0x00, 0x0E, 0x00]
        }),
        "version ACK"
    );

    let enable = decode(&[
        0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0xFF, 0x01, 0x00, 0x00, 0x04, 0x03, 0x02, 0x01,
    ]);
    assert_eq!(
        enable.frame(),
        Some(Frame::Ack {
            word: 0x01FF,
            payload: &[0x00, 0x00]
        }),
        "enable config ACK"
    );

    let period = decode(&[
        0xFD, 0xFC, 0xFB, 0xFA, 0x06, 0x00, 0x70, 0x01, 0xE8, 0x03, 0x00, 0x00, 0x04, 0x03, 0x02,
        0x01,
    ]);
    assert_eq!(
        period.frame(),
        Some(Frame::Ack {
            word: 0x0170,
            payload: &[0xE8, 0x03, 0x00, 0x00]
        }),
        "report period ACK"
    );
}

/// Test: the distance report of the manual (§5.3) is 2033.87 mm.
#[test]
fn distance_report_decodes() {
    let decoder = decode(&[
        0xF4, 0xF3, 0xF2, 0xF1, 0x04, 0x00, 0xFD, 0x3B, 0xFE, 0x44, 0xF8, 0xF7, 0xF6, 0xF5,
    ]);
    let Some(Frame::Report(report)) = decoder.frame() else {
        panic!("no report");
    };

    assert!(
        (report.distance_mm - 2033.87).abs() < 0.01,
        "{}",
        report.distance_mm
    );
    assert_eq!(report.spectrum, None, "distance mode");
}
