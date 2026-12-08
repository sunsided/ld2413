# Hardware

## What the HLK-LD2413 is

The HLK-LD2413 is ICLegend's XenD/P108Y reference design. The front silkscreen reads
"XEN10x F403 ASG 2023/01" (Hi-Link manual Fig. 3-1). The board carries:

| Part | Role |
|---|---|
| U2, ICLegend S5KM312CL | 24 GHz FMCW radar SoC (23–27 GHz, 2 RX on chip, 1 TX / 1 RX used here) |
| U4, Puya PY32F403 (Cortex-M4) | Runs the measurement firmware and the UART protocol |
| Antenna array | Directional, beam about ±12° |

The radar chip is not on the connector. The host talks only to the MCU firmware. Raw ADC or
complex FFT data needs custom MCU firmware (see the
[`s5km312cl`](https://github.com/sunsided/s5km312cl) repository for the chip side).

The PY32F403 part number is inferred from the "F403" silkscreen. The ICLegend manual (UM10036
§3) names the Keil pack `Puya.PY32F4xx_DFP` and recommends J-Link V9+ or CMSIS-DAP.

## J1: power and UART (5 pins)

Hi-Link manual table 3-1. UM10036 lists the same names with garbled function labels.

| Pin | Name | Function | Level |
|---|---|---|---|
| 1 | 3V3 | Supply | 3.0–3.6 V, typ. 3.3 V |
| 2 | GND | Ground | |
| 3 | OT1 | UART TX (module to host) | 0–3.3 V |
| 4 | RX | UART RX (host to module) | 0–3.3 V |
| 5 | OT2 | I/O, undocumented | 0–3.3 V |

UART: 115200 baud, 8N1. The baud rate is fixed in the firmware (UM10036 §9.2).

## J2: SWD (4 pads, back side)

Hi-Link manual table 3-2 and UM10036 table 3-2:

| Pin | Name | Probe signal |
|---|---|---|
| 1 | 3V3 | VTref |
| 2 | CLK | SWCLK |
| 3 | DIO | SWDIO |
| 4 | GND | GND |

The pad order you see depends on how you hold the board: rotated by 180°, it reads GND, DIO,
CLK, 3V3. **Check with a continuity meter before you attach a probe**: pin 4 to J1 GND, pin 1
to J1 3V3. A 2.54 mm pogo-pin clamp avoids soldering; measure the pad pitch first.

## Reading the factory firmware (not done yet)

1. Power the board from its own 3.3 V supply. Connect probe GND and VTref.
2. Identify the target. If probe-rs has no PY32F403 target, generate one from the
   `Puya.PY32F4xx_DFP` pack with `target-gen`, or use pyOCD with the pack.
3. Read the option bytes. Note the readout protection (RDP) level.
4. If RDP allows it, dump the whole flash and keep the image safe.

> [!CAUTION]
> Do not clear readout protection before you have a confirmed backup. On this MCU family,
> lowering RDP mass-erases the flash: the Hi-Link firmware is then gone for good.

## RF

The S5KM312CL can sweep 23–27 GHz with up to 4 GHz bandwidth. The factory firmware sets the
band; it is not documented. Custom firmware must keep the sweep inside the band that is
allowed where it runs. The `s5km312cl` driver's guard allows the 24.000–24.250 GHz ISM band;
EU short-range-device rules for radar of this kind may be narrower (24.05–24.25 GHz), so check
the rules that apply before you transmit.
