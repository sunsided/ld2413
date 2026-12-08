# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0](https://github.com/sunsided/ld2413/releases/tag/ld2413-commands-v0.1.0) - 2026-12-08

### Added

- `Opcode` with the eleven command words of the Hi-Link and ICLegend manuals.
- One command type per command word, with value encoding and range checks.
- `Status`, `FirmwareVersion` and `ReportPeriod` ACK payloads. They read the leading fields
  and ignore extra bytes.
