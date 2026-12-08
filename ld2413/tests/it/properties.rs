//! Property tests of the frame decoder.

use ld2413::frame::{Decoder, Frame};
use proptest::prelude::*;

/// Builds a distance report frame for `distance`.
fn report(distance: f32) -> Vec<u8> {
    let mut frame = vec![0xF4, 0xF3, 0xF2, 0xF1, 0x04, 0x00];
    frame.extend(distance.to_le_bytes());
    frame.extend([0xF8, 0xF7, 0xF6, 0xF5]);
    frame
}

/// Pushes `bytes` and returns the distances of all complete reports.
fn distances(bytes: &[u8]) -> Vec<u32> {
    let mut decoder = Decoder::<64>::new();
    let mut found = Vec::new();

    for &byte in bytes {
        if !matches!(decoder.push(byte), Ok(Some(_))) {
            continue;
        }

        if let Some(Frame::Report(report)) = decoder.frame() {
            found.push(report.distance_mm.to_bits());
        }
    }

    found
}

proptest! {
    /// Test: arbitrary bytes never panic the decoder.
    #[test]
    fn arbitrary_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let mut decoder = Decoder::<32>::new();
        for byte in bytes {
            let _pushed = decoder.push(byte);
            let _frame = decoder.frame();
        }
    }

    /// Test: a report after garbage that holds no header byte is found.
    #[test]
    fn resyncs_after_garbage(
        garbage in proptest::collection::vec(any::<u8>().prop_filter("no header start", |b| *b != 0xF4 && *b != 0xFD), 0..64),
        distance in any::<f32>(),
    ) {
        let mut bytes = garbage;
        bytes.extend(report(distance));
        prop_assert_eq!(distances(&bytes), vec![distance.to_bits()]);
    }

    /// Test: consecutive reports are all found.
    #[test]
    fn back_to_back_reports(values in proptest::collection::vec(any::<f32>(), 1..8)) {
        let bytes: Vec<u8> = values.iter().flat_map(|&v| report(v)).collect();
        let expected: Vec<u32> = values.iter().map(|v| v.to_bits()).collect();
        prop_assert_eq!(distances(&bytes), expected);
    }

    /// Test: a length field beyond the buffer is rejected, and the next frame still decodes.
    #[test]
    fn oversize_length_is_dropped(len in 55_u16..) {
        let mut bytes = vec![0xF4, 0xF3, 0xF2, 0xF1];
        bytes.extend(len.to_le_bytes());
        bytes.extend(report(1.5));
        prop_assert_eq!(distances(&bytes), vec![1.5_f32.to_bits()]);
    }
}
