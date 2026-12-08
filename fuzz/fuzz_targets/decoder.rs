//! Fuzzes the frame decoder: any byte stream, with a small and a spectrum-sized buffer.
#![no_main]

use ld2413::frame::{Decoder, Frame};
use libfuzzer_sys::fuzz_target;

/// Feeds `data` to a decoder of `N` bytes and checks every complete frame.
fn run<const N: usize>(data: &[u8]) {
    let mut decoder = Decoder::<N>::new();

    for &byte in data {
        if let Ok(Some(_)) = decoder.push(byte) {
            match decoder.frame() {
                Some(Frame::Report(report)) => {
                    if let Some(spectrum) = report.spectrum {
                        assert_eq!(spectrum.iter().count(), spectrum.len(), "bin count");
                    }
                }
                Some(Frame::Ack { .. }) => {}
                None => panic!("push reported a frame that frame() does not return"),
            }
        }
    }
}

fuzz_target!(|data: &[u8]| {
    run::<14>(data);
    run::<2062>(data);
});
