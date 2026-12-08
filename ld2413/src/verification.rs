//! Kani proofs of the frame decoder and encoder.

use crate::frame::{Decoder, MAX_COMMAND_FRAME_LEN, encode};
use ld2413_commands::{SetDistanceOffset, SetMinDistance};

/// Proof: the decoder never reads or writes out of bounds, for any 20 bytes.
#[kani::proof]
#[kani::unwind(22)]
fn decoder_never_panics() {
    let mut decoder = Decoder::<16>::new();
    let bytes: [u8; 20] = kani::any();

    for byte in bytes {
        let _pushed = decoder.push(byte);
        let _frame = decoder.frame();
    }
}

/// Proof: every valid minimum distance encodes into a 14-byte frame.
#[kani::proof]
fn encode_fits_the_command_buffer() {
    let mm: u16 = kani::any();
    kani::assume(SetMinDistance::new(mm).is_some());

    let mut out = [0; MAX_COMMAND_FRAME_LEN];
    let command = SetMinDistance::new(mm);
    let encoded = command.map(|command| encode(&command, &mut out));
    assert_eq!(encoded, Some(Ok(14)), "frame length");
}

/// Proof: the offset sign byte is 0 or 1.
#[kani::proof]
fn offset_sign_is_a_flag() {
    let mm: i8 = kani::any();
    if let Some(command) = SetDistanceOffset::new(mm) {
        let [_, sign] = hardware_commands::ToBits::to_bits(&command);
        assert!(sign <= 1, "sign flag");
    }
}
