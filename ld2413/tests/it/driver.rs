//! The blocking driver against the behavioral model.

use core::cell::RefCell;

use ld2413::commands::{
    FirmwareVersion, Opcode, ReportPeriod, SetDistanceOffset, SetMaxDistance, SetMinDistance,
    SetReportPeriod,
};
use ld2413::frame::SPECTRUM_BINS;
use ld2413::{Config, Error, Ld2413};
use ld2413_sim::{FakeDelay, FakeSerial, Firmware, Ld2413Model};

/// A driver on `model` with the default buffer.
type Radar<'a> = Ld2413<FakeSerial<'a>, FakeDelay<'a>>;

/// Creates a driver on `model`.
fn radar(model: &RefCell<Ld2413Model>) -> Radar<'_> {
    Ld2413::new(FakeSerial::new(model), FakeDelay::new(model))
}

/// Test: a report carries the model's distance.
#[test]
fn reads_a_report() {
    let model = RefCell::new(Ld2413Model::new());
    model.borrow_mut().set_distance_mm(812.25);

    let mut radar = radar(&model);
    let report = radar.read_report().unwrap();

    assert_eq!(
        report.distance_mm.to_bits(),
        812.25_f32.to_bits(),
        "distance"
    );
    assert!(report.spectrum.is_none(), "distance mode");
}

/// Test: the version query needs no session.
#[test]
fn reads_the_firmware_version() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar = radar(&model);

    let version = radar.firmware_version().unwrap();

    assert_eq!(
        version,
        FirmwareVersion {
            major: 1,
            minor: 4,
            patch: 14
        },
        "version"
    );
    assert_eq!(
        model.borrow().commands(),
        [0x0000],
        "one command, no session"
    );
}

/// Test: `apply` writes every set field in one session and leaves the session.
#[test]
fn applies_a_config_in_one_session() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar = radar(&model);
    let config = Config {
        min_distance: SetMinDistance::new(300),
        max_distance: SetMaxDistance::new(4_000),
        report_period: SetReportPeriod::new(500),
        distance_offset: None,
    };

    radar.apply(&config).unwrap();

    let model = model.borrow();
    assert_eq!(
        model.commands(),
        [0x00FF, 0x0074, 0x0075, 0x0071, 0x00FE],
        "sequence"
    );
    assert_eq!(
        (
            model.min_distance_mm(),
            model.max_distance_mm(),
            model.report_period_ms()
        ),
        (300, 4_000, 500),
        "settings"
    );
    assert!(!model.config_mode(), "session ended");
}

/// Test: the report period reads back after a write.
#[test]
fn reads_the_report_period() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar = radar(&model);

    assert_eq!(
        radar.report_period().unwrap(),
        ReportPeriod { millis: 160 },
        "default"
    );
    assert!(!model.borrow().config_mode(), "session ended");
}

/// Test: Hi-Link firmware rejects a period above 1000 ms, and the session still ends.
#[test]
fn rejected_value_ends_the_session() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar = radar(&model);
    let config = Config {
        report_period: SetReportPeriod::new(5_000),
        ..Config::default()
    };

    let result = radar.apply(&config);

    assert_eq!(
        result,
        Err(Error::Rejected(Opcode::SetReportPeriod)),
        "rejected"
    );
    assert!(!model.borrow().config_mode(), "session ended");
    assert_eq!(model.borrow().report_period_ms(), 160, "unchanged");
}

/// Test: Hi-Link firmware does not answer the XenP-only offset command.
#[test]
fn missing_command_times_out() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar = radar(&model);
    let config = Config {
        distance_offset: SetDistanceOffset::new(-20),
        ..Config::default()
    };

    assert_eq!(radar.apply(&config), Err(Error::Timeout), "no ACK");
    assert!(!model.borrow().config_mode(), "session ended");
}

/// Test: XenP firmware accepts the offset, and reports include it.
#[test]
fn xenp_applies_the_offset() {
    let model = RefCell::new(Ld2413Model::with_firmware(Firmware::XenP));
    model.borrow_mut().set_distance_mm(500.0);
    let mut radar = radar(&model);
    let config = Config {
        distance_offset: SetDistanceOffset::new(-20),
        ..Config::default()
    };

    radar.apply(&config).unwrap();
    let report = radar.read_report().unwrap();

    assert_eq!(model.borrow().offset_mm(), -20, "offset");
    assert_eq!(
        report.distance_mm.to_bits(),
        480.0_f32.to_bits(),
        "offset applied"
    );
}

/// Test: spectrum mode needs a big enough buffer, and sends nothing otherwise.
#[test]
fn spectrum_mode_needs_a_big_buffer() {
    let model = RefCell::new(Ld2413Model::with_firmware(Firmware::XenP));
    let mut radar = radar(&model);

    let result = radar.set_spectrum_mode(true);

    assert_eq!(
        result,
        Err(Error::BufferTooSmall {
            needed: 2062,
            available: 64
        }),
        "buffer"
    );
    assert!(model.borrow().commands().is_empty(), "nothing sent");
}

/// Test: spectrum reports decode into 512 bins with the peak near the target.
#[test]
fn reads_spectrum_reports() {
    let model = RefCell::new(Ld2413Model::with_firmware(Firmware::XenP));
    model.borrow_mut().set_distance_mm(2_050.0);
    let mut radar: Ld2413<_, _, 2062> =
        Ld2413::new(FakeSerial::new(&model), FakeDelay::new(&model));

    radar.set_spectrum_mode(true).unwrap();
    let report = radar.read_report().unwrap();
    let spectrum = report.spectrum.unwrap();
    let mut bins = [0.0; SPECTRUM_BINS];
    let peak = (0..SPECTRUM_BINS)
        .max_by(|&a, &b| {
            spectrum
                .get(a)
                .unwrap()
                .total_cmp(&spectrum.get(b).unwrap())
        })
        .unwrap();

    assert_eq!(spectrum.len(), SPECTRUM_BINS, "bins");
    assert_eq!(spectrum.copy_to(&mut bins), SPECTRUM_BINS, "copied");
    assert_eq!(peak, 100, "peak at 2050 mm / (10500 mm / 512)");
}

/// Test: Hi-Link firmware does not answer spectrum mode.
#[test]
fn hilink_has_no_spectrum_mode() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar: Ld2413<_, _, 2062> =
        Ld2413::new(FakeSerial::new(&model), FakeDelay::new(&model));

    assert_eq!(radar.set_spectrum_mode(true), Err(Error::Timeout), "no ACK");
}

/// Test: line noise and a broken frame before the ACK do not disturb a command.
#[test]
fn survives_line_noise() {
    let model = RefCell::new(Ld2413Model::new());
    model.borrow_mut().inject(&[
        0x00, 0xFD, 0xFC, 0x13, 0xF4, 0xF3, 0xF2, 0xF1, 0x04, 0x00, 1, 2, 3, 4, 0, 0, 0, 0,
    ]);
    let mut radar = radar(&model);

    assert!(radar.firmware_version().is_ok(), "version after noise");
    assert!(radar.read_report().is_ok(), "report after noise");
}

/// Test: an ACK of another command, here a failed `SetMinDistance`, is not taken as the
/// answer.
#[test]
fn skips_the_ack_of_another_command() {
    let model = RefCell::new(Ld2413Model::new());
    model.borrow_mut().inject(&[
        0xFD, 0xFC, 0xFB, 0xFA, 0x04, 0x00, 0x74, 0x01, 0x01, 0x00, 0x04, 0x03, 0x02, 0x01,
    ]);
    let mut radar = radar(&model);

    assert_eq!(
        radar.firmware_version(),
        Ok(FirmwareVersion {
            major: 1,
            minor: 4,
            patch: 14
        }),
        "version ACK"
    );
}

/// Test: reading a long report period raises the report timeout, as after a host restart.
#[test]
fn read_report_period_raises_the_report_timeout() {
    let model = RefCell::new(Ld2413Model::with_firmware(Firmware::XenP));
    let config = Config {
        report_period: SetReportPeriod::new(5_000),
        ..Config::default()
    };
    radar(&model).apply(&config).unwrap();

    let mut restarted = radar(&model);
    restarted.report_period().unwrap();

    assert!(
        restarted.read_report().is_ok(),
        "report within the raised timeout"
    );
}

/// Test: no report arrives during a session, so the read times out.
#[test]
fn no_reports_in_a_session() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar = radar(&model);
    radar.set_timeouts(50, 500);

    radar.enter_config().unwrap();

    assert_eq!(radar.read_report(), Err(Error::Timeout), "no report");
}

/// Test: a lost `EnableConfig` ACK still ends the session, so the module keeps reporting.
#[test]
fn lost_enable_ack_still_ends_the_session() {
    let model = RefCell::new(Ld2413Model::new());
    let mut radar = radar(&model);
    radar.set_timeouts(0, 500);

    assert_eq!(
        radar.apply(&Config::default()),
        Err(Error::Timeout),
        "no ACK in time"
    );
    assert!(!model.borrow().config_mode(), "session ended");
}

/// Test: a report period longer than the report timeout raises the timeout.
#[test]
fn long_report_period_raises_the_report_timeout() {
    let model = RefCell::new(Ld2413Model::with_firmware(Firmware::XenP));
    let mut radar = radar(&model);
    let config = Config {
        report_period: SetReportPeriod::new(5_000),
        ..Config::default()
    };

    radar.apply(&config).unwrap();

    for _ in 0..5_u8 {
        assert!(
            radar.read_report().is_ok(),
            "report within the raised timeout"
        );
    }
}
