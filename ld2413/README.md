# ld2413

A platform-agnostic, `no_std` driver for the Hi-Link HLK-LD2413 24 GHz FMCW radar distance
module, on [`embedded-io`](https://crates.io/crates/embedded-io) and, behind the `async`
feature, on [`embedded-io-async`](https://crates.io/crates/embedded-io-async).

The HLK-LD2413 is ICLegend's `XenP108Y` reference design (board marking "XEN108"): an
S5KM312CL radar SoC behind a PY32F403 MCU. The MCU firmware measures the distance and reports
it over a UART at 115200 baud, 8N1, 3.3 V logic.

## Features

- Distance reports, and 512-bin magnitude spectra on firmware that has spectrum mode.
- Detection range, report period and distance offset in one configuration session.
- Firmware version, report period and noise threshold calibration.
- Timeouts on every wait, so a command that the firmware does not know fails cleanly.
- Blocking and async drivers from one source. `defmt` support behind the `defmt` feature.

The port must implement `embedded_io::Read`, `Write` and `ReadReady` (async: the
`embedded-io-async` traits plus `ReadReady`), for example a buffered UART driver.

```rust
# use core::cell::RefCell;
# use ld2413_sim::{FakeDelay, FakeSerial, Ld2413Model};
use ld2413::commands::{SetMaxDistance, SetMinDistance};
use ld2413::{Config, Ld2413};

# let model = RefCell::new(Ld2413Model::new());
# let (serial, delay) = (FakeSerial::new(&model), FakeDelay::new(&model));
let mut radar: Ld2413<_, _> = Ld2413::new(serial, delay);

println!("firmware {}", radar.firmware_version()?);
radar.apply(&Config {
    min_distance: SetMinDistance::new(300),
    max_distance: SetMaxDistance::new(4_000),
    ..Config::default()
})?;

let report = radar.read_report()?;
println!("{} mm", report.distance_mm);
# Ok::<(), ld2413::Error<core::convert::Infallible>>(())
```

## Spectrum mode

The ICLegend manual documents command `0x0077`, which adds 512 `f32` magnitude bins to each
report (2062-byte frames). The Hi-Link manual does not list it. Use a driver with a 2062-byte
buffer, `Ld2413<_, _, 2062>`. The bins have no phase, and the manuals give neither their unit
nor their range spacing. `Spectrum::copy_to` copies them into an `[f32]` buffer for further
processing, for example with the [`radar-dsp`](https://crates.io/crates/radar-dsp) crate. Its
CFAR works on two-dimensional range-Doppler maps; a one-dimensional detector for this
spectrum does not exist yet.

## Not verified on hardware

The driver follows the Hi-Link manual V1.0 and ICLegend UM10036 Rev 1.1, and is tested against
their byte examples and a behavioral model. It has not run against a module yet.

## License

Licensed under the European Union Public Licence 1.2
([LICENSE-EUPL](https://github.com/sunsided/ld2413/blob/main/LICENSE-EUPL)), the MIT license
([LICENSE-MIT](https://github.com/sunsided/ld2413/blob/main/LICENSE-MIT)) or the Apache License
2.0 ([LICENSE-APACHE](https://github.com/sunsided/ld2413/blob/main/LICENSE-APACHE)), at your
option.
