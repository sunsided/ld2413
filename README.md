# Hi-Link HLK-LD2413 24 GHz Radar

`no_std` Rust driver for the Hi-Link HLK-LD2413 24 GHz FMCW radar distance module: blocking on
[`embedded-io`](https://crates.io/crates/embedded-io), async on
[`embedded-io-async`](https://crates.io/crates/embedded-io-async).

| Crate | Role |
|---|---|
| [`ld2413`](https://github.com/sunsided/ld2413/tree/main/ld2413) | The driver: framing, configuration sessions, reports |
| [`ld2413-commands`](https://github.com/sunsided/ld2413/tree/main/ld2413-commands) | Typed commands and ACK payloads on [`hardware-commands`](https://crates.io/crates/hardware-commands) |
| `ld2413-sim` | Behavioral model of the module for tests (not published) |

```mermaid
flowchart LR
    host["host MCU<br/>ld2413"] -- "UART 115200 8N1" --> mcu["PY32F403<br/>module firmware"]
    mcu -- "undocumented" --> soc["S5KM312CL<br/>24 GHz FMCW SoC"]
```

## The module

The HLK-LD2413 is ICLegend's XenD/P108Y reference design (board marking "XEN108"). An
S5KM312CL radar SoC sits behind a PY32F403 MCU, and the MCU firmware reports a filtered
distance over the UART. On firmware that supports it, spectrum mode adds a 512-bin magnitude
spectrum to each report. The firmware can be replaced over SWD; see
[docs/hardware.md](https://github.com/sunsided/ld2413/blob/main/docs/hardware.md).

## Datasheet notes

[docs/protocol.md](https://github.com/sunsided/ld2413/blob/main/docs/protocol.md) lists every
protocol fact with its source, and marks the conflicts between the Hi-Link manual and the
ICLegend manual. Two of them matter most:

- **ACK payloads.** The generic ACK table puts a status word in every ACK. The read commands
  (`0x0000`, `0x0070`) carry only their value. The driver follows the examples, and decodes
  the payload per command.
- **XenP-only commands.** Distance offset (`0x0073`), distance mode (`0x0076`) and spectrum
  mode (`0x0077`) appear only in the ICLegend manual. Hi-Link firmware may ignore them; the
  driver then returns `Error::Timeout`.

## Status

Written from the manuals, without a module on the bench. The tests check the manuals' byte
examples and run the driver against a behavioral model. Hardware validation is open.

## License

Licensed under the European Union Public Licence 1.2
([LICENSE-EUPL](https://github.com/sunsided/ld2413/blob/main/LICENSE-EUPL)), the MIT license
([LICENSE-MIT](https://github.com/sunsided/ld2413/blob/main/LICENSE-MIT)) or the Apache License
2.0 ([LICENSE-APACHE](https://github.com/sunsided/ld2413/blob/main/LICENSE-APACHE)), at your
option. The vendor documents are not in the repository; their sources and hashes are in
[docs/datasheets/README.md](https://github.com/sunsided/ld2413/blob/main/docs/datasheets/README.md).
