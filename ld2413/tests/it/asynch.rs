//! The async driver against the behavioral model.

use core::cell::RefCell;

use embassy_futures::block_on;
use ld2413::asynch::Ld2413;
use ld2413::commands::{FirmwareVersion, SetMinDistance};
use ld2413::{Config, Error};
use ld2413_sim::{FakeDelay, FakeSerial, Ld2413Model};

/// Test: the async driver reads a version, applies a config and reads a report.
#[test]
fn async_driver_round_trip() {
    let model = RefCell::new(Ld2413Model::new());
    model.borrow_mut().set_distance_mm(640.0);
    let mut radar: Ld2413<_, _> = Ld2413::new(FakeSerial::new(&model), FakeDelay::new(&model));
    let config = Config {
        min_distance: SetMinDistance::new(400),
        ..Config::default()
    };

    let version = block_on(radar.firmware_version()).unwrap();
    block_on(radar.apply(&config)).unwrap();
    let distance = block_on(radar.read_report()).unwrap().distance_mm;

    assert_eq!(
        version,
        FirmwareVersion {
            major: 1,
            minor: 4,
            patch: 14
        },
        "version"
    );
    assert_eq!(model.borrow().min_distance_mm(), 400, "min distance");
    assert_eq!(distance.to_bits(), 640.0_f32.to_bits(), "distance");
}

/// Test: the async driver times out on a command the firmware does not know.
#[test]
fn async_driver_times_out() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar: Ld2413<_, _, 2062> =
        Ld2413::new(FakeSerial::new(&model), FakeDelay::new(&model));

    assert_eq!(
        block_on(radar.set_spectrum_mode(true)),
        Err(Error::Timeout),
        "no ACK"
    );
}
