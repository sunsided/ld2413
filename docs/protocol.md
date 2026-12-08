# UART protocol

Sources:
- **HL**: Hi-Link HLK-LD2413 user manual V1.0, §5.
- **UM**: ICLegend UM10036 XenD/P108Y user manual Rev 1.1, §5.

Download links and hashes: [datasheets/README.md](datasheets/README.md).

Status tags: **CONFIRMED** means the manual states it and the examples agree. **CONFLICT**
means the sources disagree; the driver follows the examples. **UNVERIFIED** means no capture
from a real module checks it yet.

No item has been checked against a module by this project yet.

## Link

| Item | Value | Status |
|---|---|---|
| Baud, format | 115200, 8 data bits, no parity, 1 stop bit | CONFIRMED (HL, UM) |
| Byte order | Little-endian for every multi-byte field | CONFIRMED (examples) |

## Command and ACK frames

```text
FD FC FB FA | len: u16 | word: u16 | value[N] | 04 03 02 01
```

- `len` = 2 + N: the command word plus the value. CONFIRMED.
- The ACK uses the same frame. Its word is the command word with bit 8 set (`0x0074` →
  `0x0174`). CONFIRMED.
- ACK payload: **CONFLICT**. HL table 5-4 gives every ACK a 2-byte status. The examples
  disagree:
  - Write commands: 2-byte status, `0` success, `1` failure.
  - `0x0000`: three `u16` (major, minor, patch). `01 00 04 00 0E 00` = 1.4.14.
  - `0x0070`: one `u32` in ms. `E8 03 00 00` = 1000 ms.

  The driver follows the examples. Third-party parsers that ran on hardware
  (matztam/hlk-ld2413-reader) read the version at the same offsets.
- Session: `0x00FF` with value `01 00` starts it. `0x00FE` ends it. Other commands outside a
  session have no effect. CONFIRMED (HL §5.2.2). UM's example shows length `02 00` for
  `0x00FF`; that is a typo for `04 00`.

| Word | Function | Value | Answer | Source |
|---|---|---|---|---|
| `0x0000` | Read firmware version | — | 3 × u16 | HL, UM |
| `0x00FF` | Enable configuration | `01 00` | status | HL, UM |
| `0x00FE` | End configuration | — | status | HL, UM |
| `0x0074` | Minimum distance | u16 mm, 150–10500 | status | HL, UM |
| `0x0075` | Maximum distance | u16 mm, 150–10500 | status | HL, UM |
| `0x0071` | Report period | u16 ms | status | HL: 50–1000, default 160; UM: 50–60000, default 1000 |
| `0x0070` | Read report period | — | u32 ms | HL, UM |
| `0x0072` | Update threshold | — | status | HL only |
| `0x0073` | Distance offset | magnitude u8 (≤ 100 mm), sign u8 (0 +, 1 −) | status | UM only, UNVERIFIED on Hi-Link firmware |
| `0x0076` | Distance-only reports | — | status | UM only, UNVERIFIED on Hi-Link firmware |
| `0x0077` | Distance + spectrum reports | — (UM example shows `F4 01`, likely a copy error) | status | UM only, UNVERIFIED on Hi-Link firmware |

Factory defaults (HL): minimum 250 mm, maximum 7500 mm, offset 0.

Neither manual documents a factory reset, restart, baud-rate change or ID query.

## Report frames

```text
F4 F3 F2 F1 | len: u16 | distance: f32 mm [| 512 × f32] | F8 F7 F6 F5
```

| Mode | `len` | Frame | Status |
|---|---|---|---|
| Distance | `04 00` | 14 bytes | CONFIRMED. HL prose writes "00 04"; the bytes and hardware parsers use `04 00` |
| Spectrum | `04 08` (2052) | 2062 bytes | Length from UM table 5-6; the field value is computed, UNVERIFIED |

- Example: `FD 3B FE 44` = 2033.87 mm (HL §5.3).
- The spectrum's unit and bin spacing are not documented. The values are magnitudes.

## Behavior

- An uncalibrated unit reports 0. To calibrate: point the module at open sky or an absorber,
  run it for about 10 s, then send `0x0072` (HL §4.2.2, §9.5).
- Step response: 90 % of a step after about 2.4 s at a 160 ms period, longer at longer
  periods (HL §9.4).
- Range 0.15–10 m, up to 10.5 m on water or ground.
- The driver assumes the module sends no reports during a session. The manuals do not say;
  the driver skips reports that arrive anyway.

## Third-party implementations (references only, not used)

- [tekk/hlk-ld2413](https://github.com/tekk/hlk-ld2413) (Arduino). Its `0x00A2` factory reset
  is a guess by its author.
- [matztam/hlk-ld2413-reader](https://github.com/matztam/hlk-ld2413-reader) (Python)
- [qqqlab/madflight](https://github.com/qqqlab/madflight), `RdrGizmoLD2413.h`
- ESPHome external components: `ha-china/esphome_external_componnets`,
  `Averyy/esphome-custom-components`
