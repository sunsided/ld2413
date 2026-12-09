//! Integration tests of the LD2413 driver.

#[cfg(feature = "async")]
mod asynch;
mod driver;
mod golden;
mod properties;
mod timing;
