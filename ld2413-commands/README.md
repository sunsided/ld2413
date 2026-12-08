# ld2413-commands

Typed UART commands and ACK payloads of the Hi-Link HLK-LD2413 24 GHz FMCW radar module
(ICLegend `XenP108Y` reference design, S5KM312CL radar SoC).

- `Opcode` lists the command words.
- One type per command implements `hardware_commands::Command`, `ToBits` for its value bytes
  and `Query` for its ACK payload.
- `Status`, `FirmwareVersion` and `ReportPeriod` are the decoded ACK payloads.

Framing belongs to the transport. The [`ld2413`](https://crates.io/crates/ld2413) driver adds
it.

```rust
use ld2413_commands::prelude::*;
use ld2413_commands::{FirmwareVersion, ReadFirmwareVersion, SetMaxDistance};

// Hi-Link manual §5.2.5: maximum distance 1000 mm.
let command = SetMaxDistance::new(1000).unwrap();
assert_eq!(command.to_bits(), [0xE8, 0x03]);
assert!(SetMaxDistance::new(20_000).is_none());

// Hi-Link manual §5.2.1: ACK payload of the version query.
let version = ReadFirmwareVersion::decode(&[0x01, 0x00, 0x04, 0x00, 0x0E, 0x00]).unwrap();
assert_eq!(version, FirmwareVersion { major: 1, minor: 4, patch: 14 });
```

## Not verified on hardware

The command set comes from the Hi-Link manual V1.0 and ICLegend UM10036 Rev 1.1. The commands
`SetDistanceOffset`, `DistanceMode` and `SpectrumMode` are only in the ICLegend manual. Hi-Link
firmware may not support them.

## License

Licensed under the European Union Public Licence 1.2
([LICENSE-EUPL](https://github.com/sunsided/ld2413/blob/main/LICENSE-EUPL)), the MIT license
([LICENSE-MIT](https://github.com/sunsided/ld2413/blob/main/LICENSE-MIT)) or the Apache License
2.0 ([LICENSE-APACHE](https://github.com/sunsided/ld2413/blob/main/LICENSE-APACHE)), at your
option.
