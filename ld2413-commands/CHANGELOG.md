# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Opcode` with the eleven command words of the Hi-Link and ICLegend manuals.
- One command type per command word, with value encoding and range checks.
- `Status`, `FirmwareVersion` and `ReportPeriod` ACK payloads. They read the leading fields
  and ignore extra bytes.
