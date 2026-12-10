//! The payload of a report frame: the distance, and in spectrum mode the spectrum.

/// One report of the module.
#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Report<'a> {
    /// The measured distance in millimeters.
    ///
    /// The factory firmware filters it heavily: 90 % of a step change takes about 2.4 s at a
    /// 160 ms report period (Hi-Link manual §9.4), and longer at longer periods. An
    /// uncalibrated module reports `0.0`.
    pub distance_mm: f32,
    /// The spectrum, in spectrum mode only. `None` in distance mode.
    pub spectrum: Option<Spectrum<'a>>,
}

/// The spectrum of a report in spectrum mode: little-endian `f32` values, one per range bin.
///
/// The manuals give neither the unit nor the range of a bin. The values are magnitudes, with
/// no phase. A spectrum frame holds [`SPECTRUM_BINS`](crate::frame::SPECTRUM_BINS) bins.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Spectrum<'a> {
    /// The raw bins, 4 bytes each. The length is a multiple of 4.
    bytes: &'a [u8],
}

impl<'a> Spectrum<'a> {
    /// Wraps the raw bins. Returns `None` if the length is not a multiple of 4.
    #[must_use]
    pub fn new(bytes: &'a [u8]) -> Option<Self> {
        (bytes.len().trailing_zeros() >= 2).then_some(Self { bytes })
    }

    /// Returns the number of bins.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.bytes.len() / 4
    }

    /// Returns `true` if the spectrum has no bins.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Returns the raw little-endian bytes of the bins.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns bin `index`, or `None` if it is out of range.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<f32> {
        self.bytes
            .chunks_exact(4)
            .nth(index)?
            .first_chunk::<4>()
            .copied()
            .map(f32::from_le_bytes)
    }

    /// Returns an iterator over the bins.
    pub fn iter(&self) -> impl Iterator<Item = f32> + 'a {
        self.bytes
            .chunks_exact(4)
            .filter_map(|chunk| chunk.first_chunk::<4>().copied().map(f32::from_le_bytes))
    }

    /// Copies the bins into `out` and returns how many it copied: the smaller of
    /// [`len`](Self::len) and `out.len()`.
    pub fn copy_to(&self, out: &mut [f32]) -> usize {
        out.iter_mut()
            .zip(self.iter())
            .map(|(slot, value)| *slot = value)
            .count()
    }
}
