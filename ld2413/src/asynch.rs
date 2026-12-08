//! Async driver on `embedded-io-async` and `embedded-hal-async`.
//!
//! Mirrors the blocking [`Ld2413`](crate::Ld2413) on [`AsyncInterface`](crate::AsyncInterface):
//! both are generated from the same source.

crate::driver::define_driver!(
    crate::AsyncInterface,
    embedded_hal_async::delay::DelayNs,
    [async],
    [.await]
);
