//! The driver body, shared by the blocking and the async driver.
//!
//! [`define_driver!`] expands once with plain functions on [`Interface`](crate::Interface)
//! and once with `async` functions on [`AsyncInterface`](crate::AsyncInterface), inserting
//! `.await` after every port and delay access. All decoding lives outside the macro.

use hardware_commands::BufferTooSmall;
use ld2413_commands::{
    Opcode, PayloadError, SetDistanceOffset, SetMaxDistance, SetMinDistance, SetReportPeriod,
};

/// The default time the driver waits for an ACK, in milliseconds.
pub const DEFAULT_ACK_TIMEOUT_MS: u32 = 200;

/// The default time the driver waits for a report, in milliseconds.
///
/// Longer than the longest report period of Hi-Link firmware (1000 ms).
/// [`apply`](crate::Ld2413::apply) and [`report_period`](crate::Ld2413::report_period) raise
/// the report timeout to twice a longer period.
pub const DEFAULT_REPORT_TIMEOUT_MS: u32 = 2_000;

/// The default frame buffer: enough for distance-mode reports and every ACK.
pub const DEFAULT_BUFFER: usize = 64;

/// The time one byte takes on the line at 115200 baud, 8N1 (10 bits), in microseconds.
///
/// Sets the byte budget of a [`Deadline`], so a port that is never idle cannot keep the
/// driver waiting forever.
pub(crate) const BYTE_TIME_US: u32 = 87;

/// The time the driver sleeps when no byte is ready, in microseconds.
pub(crate) const POLL_INTERVAL_US: u32 = 1_000;

/// An error of the driver.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    /// A serial port error.
    Io(E),
    /// No ACK or report arrived in time.
    ///
    /// Firmware that does not know a command does not answer it. Hi-Link firmware may lack
    /// [`SetDistanceOffset`], [`DistanceMode`](ld2413_commands::DistanceMode) and
    /// [`SpectrumMode`](ld2413_commands::SpectrumMode).
    ///
    /// Reports also time out when the module sends spectrum frames and the buffer is shorter
    /// than [`SPECTRUM_FRAME_LEN`](crate::frame::SPECTRUM_FRAME_LEN): the decoder drops
    /// them. [`set_spectrum_mode(false)`](crate::Ld2413::set_spectrum_mode) switches back.
    Timeout,
    /// The module answered the command with a failure status.
    Rejected(Opcode),
    /// The ACK payload was too short for its command.
    Payload(PayloadError),
    /// The frame buffer is too small: for a command frame, or for spectrum reports (the
    /// driver needs a buffer of [`SPECTRUM_FRAME_LEN`](crate::frame::SPECTRUM_FRAME_LEN)
    /// bytes).
    BufferTooSmall {
        /// The bytes the frame needs.
        needed: usize,
        /// The bytes the buffer has.
        available: usize,
    },
}

impl<E> From<PayloadError> for Error<E> {
    fn from(error: PayloadError) -> Self {
        Self::Payload(error)
    }
}

impl<E> From<BufferTooSmall> for Error<E> {
    fn from(error: BufferTooSmall) -> Self {
        Self::BufferTooSmall {
            needed: error.needed,
            available: error.available,
        }
    }
}

/// Settings that [`apply`](crate::Ld2413::apply) writes in one configuration session.
///
/// Each `None` field stays as it is. The command types check the documented ranges when
/// they are created.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Config {
    /// The minimum detection distance.
    pub min_distance: Option<SetMinDistance>,
    /// The maximum detection distance.
    pub max_distance: Option<SetMaxDistance>,
    /// The time between two reports.
    pub report_period: Option<SetReportPeriod>,
    /// The distance offset (XenP only, see [`SetDistanceOffset`]).
    pub distance_offset: Option<SetDistanceOffset>,
}

/// Counts the time that a wait for a frame has used, against its timeout.
///
/// Only the sleeps between polls count as time: the bytes that arrive during a sleep took
/// that same time on the line. Bytes have their own budget, so a port that is never idle
/// still ends the wait.
#[derive(Debug, Copy, Clone)]
pub(crate) struct Deadline {
    /// The time left, in microseconds, spent by polls without a byte.
    remaining_us: u32,
    /// The bytes still accepted: twice what the line carries within the timeout.
    remaining_bytes: u32,
}

impl Deadline {
    /// Starts a wait of `timeout_ms` milliseconds.
    pub const fn after_ms(timeout_ms: u32) -> Self {
        let remaining_us = timeout_ms.saturating_mul(1_000);
        let line_bytes = match remaining_us.checked_div(BYTE_TIME_US) {
            Some(bytes) => bytes,
            None => 0,
        };

        Self {
            remaining_us,
            remaining_bytes: line_bytes.saturating_mul(2),
        }
    }

    /// Counts one received byte. Returns `false` once the byte budget is used up.
    pub const fn byte(&mut self) -> bool {
        let left = self.remaining_bytes > 0;
        self.remaining_bytes = self.remaining_bytes.saturating_sub(1);
        left
    }

    /// Counts one poll interval without a byte. Returns `false` once the time is up.
    pub const fn idle(&mut self) -> bool {
        let left = self.remaining_us > 0;
        self.remaining_us = self.remaining_us.saturating_sub(POLL_INTERVAL_US);
        left
    }
}

/// Defines the driver struct and its methods.
///
/// `$iface` is the interface trait, `$delay` the delay trait, `$($async)?` is empty or
/// `async`, and `$($await)*` is empty or `.await`.
macro_rules! define_driver {
    ($iface:path, $delay:path, [$($async:tt)?], [$($await:tt)*]) => {
        use $crate::driver::{
            Config, Deadline, Error, DEFAULT_ACK_TIMEOUT_MS, DEFAULT_BUFFER,
            DEFAULT_REPORT_TIMEOUT_MS,
        };
        use $crate::frame::{self, Decoder, Frame, FrameKind, Report, MAX_COMMAND_FRAME_LEN};
        use hardware_commands::{Parameters, Query, TryFromBits};
        use ld2413_commands::{
            DistanceMode, EnableConfig, EndConfig, FirmwareVersion, Opcode, PayloadError,
            ReadFirmwareVersion, ReadReportPeriod, ReportPeriod, SpectrumMode, Status,
            UpdateThreshold,
        };

        /// HLK-LD2413 driver on a serial port `S`, with delay `D` and a frame buffer of `N`
        /// bytes.
        ///
        /// The default `N` holds distance-mode reports and every ACK. Spectrum mode needs
        /// `N` of at least [`SPECTRUM_FRAME_LEN`](crate::frame::SPECTRUM_FRAME_LEN).
        ///
        /// A configuration command runs in a session, as below. Reports that arrive while
        /// the driver waits for an ACK are skipped.
        ///
        /// ```mermaid
        /// sequenceDiagram
        ///     participant Host
        ///     participant LD2413
        ///     Host->>LD2413: EnableConfig (0x00FF)
        ///     LD2413-->>Host: ACK 0x01FF, status
        ///     Host->>LD2413: command
        ///     LD2413-->>Host: ACK (command | 0x0100), payload
        ///     Host->>LD2413: EndConfig (0x00FE)
        ///     LD2413-->>Host: ACK 0x01FE, status
        /// ```
        #[derive(Debug)]
        pub struct Ld2413<S, D, const N: usize = DEFAULT_BUFFER> {
            /// The serial port, 115200 baud, 8N1.
            serial: S,
            /// The delay the driver sleeps on while no byte is ready.
            delay: D,
            /// Splits the received bytes into frames.
            decoder: Decoder<N>,
            /// The time to wait for an ACK, in milliseconds.
            ack_timeout_ms: u32,
            /// The time to wait for a report, in milliseconds.
            report_timeout_ms: u32,
        }

        impl<S, D, const N: usize> Ld2413<S, D, N>
        where
            S: $iface,
            D: $delay,
        {
            /// Creates the driver. Performs no port access.
            pub const fn new(serial: S, delay: D) -> Self {
                Self {
                    serial,
                    delay,
                    decoder: Decoder::new(),
                    ack_timeout_ms: DEFAULT_ACK_TIMEOUT_MS,
                    report_timeout_ms: DEFAULT_REPORT_TIMEOUT_MS,
                }
            }

            /// Consumes the driver and returns the serial port and the delay.
            pub fn release(self) -> (S, D) {
                (self.serial, self.delay)
            }

            /// Sets the time to wait for an ACK and for a report, in milliseconds.
            ///
            /// The report timeout must be longer than the report period.
            /// [`apply`](Self::apply) and [`report_period`](Self::report_period) raise it when
            /// they meet a longer period.
            pub const fn set_timeouts(&mut self, ack_ms: u32, report_ms: u32) {
                self.ack_timeout_ms = ack_ms;
                self.report_timeout_ms = report_ms;
            }

            /// Waits for the next report and returns it.
            ///
            /// The next report is the oldest one still in the port's receive buffer: a
            /// caller that reads less often than the report period gets stale distances.
            /// Read at least once per period, or drain the port first. ACK frames that
            /// arrive in between are skipped.
            ///
            /// # Errors
            ///
            /// - [`Error::Io`] on a port error.
            /// - [`Error::Timeout`] if no report arrives within the report timeout.
            pub $($async)? fn read_report(&mut self) -> Result<Report<'_>, Error<S::Error>> {
                let mut deadline = Deadline::after_ms(self.report_timeout_ms);

                while self.next_frame(&mut deadline)$($await)* ? != FrameKind::Report {}

                match self.decoder.frame() {
                    Some(Frame::Report(report)) => Ok(report),
                    // `next_frame` returned a complete report frame.
                    _ => Err(Error::Timeout),
                }
            }

            /// Reads the firmware version. Needs no configuration session.
            ///
            /// # Errors
            ///
            /// - [`Error::Io`] on a port error.
            /// - [`Error::Timeout`] if no ACK arrives in time.
            /// - [`Error::Payload`] if the ACK is too short.
            pub $($async)? fn firmware_version(&mut self) -> Result<FirmwareVersion, Error<S::Error>> {
                self.execute(&ReadFirmwareVersion)$($await)*
            }

            /// Reads the report period in a configuration session.
            ///
            /// A period longer than half the report timeout raises the report timeout to
            /// twice the period, as [`apply`](Self::apply) does.
            ///
            /// # Errors
            ///
            /// As [`execute`](Self::execute), for the three commands of the session.
            pub $($async)? fn report_period(&mut self) -> Result<ReportPeriod, Error<S::Error>> {
                let period = match self.enter_config()$($await)* {
                    Ok(()) => self.execute(&ReadReportPeriod)$($await)*,
                    Err(error) => Err(error),
                };

                if let Ok(period) = &period {
                    self.fit_report_timeout(period.millis);
                }

                self.finish_session(period)$($await)*
            }

            /// Writes the set fields of `config` in one configuration session.
            ///
            /// The session ends even if a command fails, including the command that starts
            /// it; the first error is returned. A report period longer than half the report
            /// timeout raises the report timeout to twice the period.
            ///
            /// # Errors
            ///
            /// As [`execute`](Self::execute), plus [`Error::Rejected`] if the module rejects
            /// a value.
            pub $($async)? fn apply(&mut self, config: &Config) -> Result<(), Error<S::Error>> {
                let result = match self.enter_config()$($await)* {
                    Ok(()) => self.write_config(config)$($await)*,
                    Err(error) => Err(error),
                };

                self.finish_session(result)$($await)*
            }

            /// Stores the current noise floor as the detection threshold
            /// ([`UpdateThreshold`]).
            ///
            /// Point the module at open space or an absorber and let it run for about 10 s
            /// first.
            ///
            /// # Errors
            ///
            /// As [`apply`](Self::apply).
            pub $($async)? fn update_threshold(&mut self) -> Result<(), Error<S::Error>> {
                let result = match self.enter_config()$($await)* {
                    Ok(()) => self.write(&UpdateThreshold)$($await)*,
                    Err(error) => Err(error),
                };

                self.finish_session(result)$($await)*
            }

            /// Switches between spectrum reports (`true`) and distance reports (`false`).
            ///
            /// *XenP only*: Hi-Link firmware may not answer, which gives
            /// [`Error::Timeout`].
            ///
            /// # Errors
            ///
            /// - [`Error::BufferTooSmall`] if `enabled` and `N` is shorter than
            ///   [`SPECTRUM_FRAME_LEN`](crate::frame::SPECTRUM_FRAME_LEN). No byte is sent.
            /// - As [`apply`](Self::apply).
            pub $($async)? fn set_spectrum_mode(&mut self, enabled: bool) -> Result<(), Error<S::Error>> {
                if enabled && N < frame::SPECTRUM_FRAME_LEN {
                    return Err(Error::BufferTooSmall {
                        needed: frame::SPECTRUM_FRAME_LEN,
                        available: N,
                    });
                }

                let result = match self.enter_config()$($await)* {
                    Ok(()) if enabled => self.write(&SpectrumMode)$($await)*,
                    Ok(()) => self.write(&DistanceMode)$($await)*,
                    Err(error) => Err(error),
                };

                self.finish_session(result)$($await)*
            }

            /// Starts a configuration session ([`EnableConfig`]).
            ///
            /// The module stops reporting and accepts settings until
            /// [`exit_config`](Self::exit_config).
            ///
            /// # Errors
            ///
            /// As [`apply`](Self::apply).
            pub $($async)? fn enter_config(&mut self) -> Result<(), Error<S::Error>> {
                self.write(&EnableConfig)$($await)*
            }

            /// Ends a configuration session ([`EndConfig`]).
            ///
            /// # Errors
            ///
            /// As [`apply`](Self::apply).
            pub $($async)? fn exit_config(&mut self) -> Result<(), Error<S::Error>> {
                self.write(&EndConfig)$($await)*
            }

            /// Sends `command` and returns its decoded ACK payload.
            ///
            /// Most commands need a configuration session; see
            /// [`enter_config`](Self::enter_config).
            ///
            /// # Errors
            ///
            /// - [`Error::BufferTooSmall`] if the command frame is longer than
            ///   [`MAX_COMMAND_FRAME_LEN`].
            /// - [`Error::Io`] on a port error.
            /// - [`Error::Timeout`] if no ACK arrives in time.
            /// - [`Error::Payload`] if the ACK is too short.
            pub $($async)? fn execute<C>(&mut self, command: &C) -> Result<C::Response, Error<S::Error>>
            where
                C: Query<Opcode = Opcode, Raw = [u8]> + Parameters,
                C::Response: TryFromBits<[u8], Error = PayloadError>,
            {
                let mut out = [0; MAX_COMMAND_FRAME_LEN];
                let len = frame::encode(command, &mut out)?;
                let bytes = out.get(..len).unwrap_or_default();

                self.decoder.reset();
                self.serial.send(bytes)$($await)*.map_err(Error::Io)?;
                self.await_ack(C::OPCODE)$($await)*?;

                match self.decoder.frame() {
                    Some(Frame::Ack { payload, .. }) => Ok(C::decode(payload)?),
                    // `await_ack` returned a complete ACK frame.
                    _ => Err(Error::Timeout),
                }
            }

            /// Sends a write command and checks its status.
            ///
            /// # Errors
            ///
            /// As [`execute`](Self::execute), plus [`Error::Rejected`] on a failure status.
            $($async)? fn write<C>(&mut self, command: &C) -> Result<(), Error<S::Error>>
            where
                C: Query<Opcode = Opcode, Raw = [u8], Response = Status> + Parameters,
            {
                match self.execute(command)$($await)*? {
                    Status::Success => Ok(()),
                    Status::Failure(_) => Err(Error::Rejected(C::OPCODE)),
                }
            }

            /// Writes the set fields of `config` inside an open session.
            ///
            /// # Errors
            ///
            /// As [`write`](Self::write), for the first failing field.
            $($async)? fn write_config(&mut self, config: &Config) -> Result<(), Error<S::Error>> {
                if let Some(command) = config.min_distance {
                    self.write(&command)$($await)*?;
                }

                if let Some(command) = config.max_distance {
                    self.write(&command)$($await)*?;
                }

                if let Some(command) = config.report_period {
                    self.write(&command)$($await)*?;
                    self.fit_report_timeout(u32::from(command.get()));
                }

                if let Some(command) = config.distance_offset {
                    self.write(&command)$($await)*?;
                }

                Ok(())
            }

            /// Raises the report timeout to twice `period_ms`, so a slow report still arrives
            /// in time.
            fn fit_report_timeout(&mut self, period_ms: u32) {
                let needed = period_ms.saturating_mul(2);
                self.report_timeout_ms = self.report_timeout_ms.max(needed);
            }

            /// Ends the session and returns `result`, or the error of ending the session if
            /// `result` is `Ok`.
            ///
            /// # Errors
            ///
            /// The error in `result`, else the error of [`exit_config`](Self::exit_config).
            $($async)? fn finish_session<T>(
                &mut self,
                result: Result<T, Error<S::Error>>,
            ) -> Result<T, Error<S::Error>> {
                let exit = self.exit_config()$($await)*;
                let value = result?;

                exit.map(|()| value)
            }

            /// Waits until the ACK of `opcode` is the complete frame in the decoder.
            ///
            /// # Errors
            ///
            /// [`Error::Io`] on a port error, [`Error::Timeout`] if the ACK does not arrive
            /// within the ACK timeout.
            $($async)? fn await_ack(&mut self, opcode: Opcode) -> Result<(), Error<S::Error>> {
                let mut deadline = Deadline::after_ms(self.ack_timeout_ms);

                loop {
                    if self.next_frame(&mut deadline)$($await)*? == FrameKind::Ack
                        && matches!(self.decoder.frame(), Some(Frame::Ack { word, .. }) if word == opcode.ack_code())
                    {
                        return Ok(());
                    }
                }
            }

            /// Feeds received bytes to the decoder until a frame is complete, and returns its
            /// kind.
            ///
            /// Invalid frames are dropped; the decoder looks for the next header.
            ///
            /// # Errors
            ///
            /// [`Error::Io`] on a port error, [`Error::Timeout`] once `deadline` runs out.
            $($async)? fn next_frame(&mut self, deadline: &mut Deadline) -> Result<FrameKind, Error<S::Error>> {
                loop {
                    match self.serial.try_receive()$($await)*.map_err(Error::Io)? {
                        Some(byte) => {
                            if let Ok(Some(kind)) = self.decoder.push(byte) {
                                return Ok(kind);
                            }

                            if !deadline.byte() {
                                return Err(Error::Timeout);
                            }
                        }
                        None => {
                            if !deadline.idle() {
                                return Err(Error::Timeout);
                            }

                            self.delay.delay_us($crate::driver::POLL_INTERVAL_US)$($await)*;
                        }
                    }
                }
            }
        }
    };
}

pub(crate) use define_driver;
