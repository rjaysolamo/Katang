#![forbid(unsafe_code)]
//! Typed host-provided audio analysis inputs for deterministic animation.
//!
//! This crate is the boundary between a host's audio-analysis pipeline and
//! KATANG animation code. It accepts already-computed values; it does not
//! capture, decode, play, or analyze audio.
//!
//! # Host responsibilities
//!
//! The host is responsible for acquiring audio, computing the envelope and
//! frequency-band levels, assigning timestamps from one monotonic clock
//! domain, deciding how often to publish samples, and choosing an acceptable
//! sample age.
//!
//! Timestamps passed to AudioAnalysisSample::new and
//! AudioAnalysisSample::is_fresh_at must use the same host-defined monotonic
//! clock domain and milliseconds as their unit. KATANG does not synchronize
//! clocks or infer time from audio buffers.
//!
//! # Values and validation
//!
//! Envelope and band levels are finite normalized values in the inclusive
//! range 0.0..=1.0. A timestamp must be finite and non-negative.
//! Constructors return AudioSampleError when these invariants are not met.
//!
//! map_normalized maps a normalized input into an inclusive parameter range.
//! It returns None for invalid inputs or bounds.
//!
//! # Example
//!
//! A host can provide one analysis sample and map its low-frequency level to
//! an animation parameter. The example uses a synthetic sample; it does not
//! open an audio device.
//!
//! ```
//! use katang_audio::{map_normalized, AudioAnalysisSample, FrequencyBands};
//!
//! let bands = match FrequencyBands::new(0.8, 0.3, 0.1) {
//!     Ok(value) => value,
//!     Err(_) => return,
//! };
//! let sample = match AudioAnalysisSample::new(1_000.0, 0.65, bands) {
//!     Ok(value) => value,
//!     Err(_) => return,
//! };
//!
//! if sample.is_fresh_at(1_016.0, 50.0) {
//!     if let Some(scale) = map_normalized(sample.bands().low(), 1.0, 1.5) {
//!         assert!((scale - 1.4).abs() <= f64::EPSILON);
//!     }
//! }
//! ```
//!
//! # Integration boundary
//!
//! Feed the mapped value into an existing KATANG tween, keyframe, spring, or
//! other animation primitive. Keep audio capture, DSP, device permissions,
//! buffering, and platform APIs in the host application.

/// Errors returned when an audio-analysis value is outside its valid domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSampleError {
    /// A timestamp must be finite and non-negative.
    InvalidTimestamp,
    /// An envelope or frequency-band value must be finite and within 0..=1.
    InvalidNormalizedValue,
}

/// Normalized low, mid, and high frequency-band levels.
///
/// Each level is finite and in the inclusive range 0.0..=1.0. The names
/// identify host-defined bands; this crate does not prescribe crossover
/// frequencies or an analysis algorithm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyBands {
    low: f64,
    mid: f64,
    high: f64,
}

impl FrequencyBands {
    /// Creates frequency-band levels in the inclusive range 0..=1.
    ///
    /// Returns AudioSampleError::InvalidNormalizedValue if any level is
    /// non-finite or outside the normalized range.
    pub fn new(low: f64, mid: f64, high: f64) -> Result<Self, AudioSampleError> {
        if !is_normalized(low) || !is_normalized(mid) || !is_normalized(high) {
            return Err(AudioSampleError::InvalidNormalizedValue);
        }
        Ok(Self { low, mid, high })
    }

    /// Returns the low-frequency level.
    #[must_use]
    pub const fn low(self) -> f64 {
        self.low
    }

    /// Returns the mid-frequency level.
    #[must_use]
    pub const fn mid(self) -> f64 {
        self.mid
    }

    /// Returns the high-frequency level.
    #[must_use]
    pub const fn high(self) -> f64 {
        self.high
    }
}

/// One host-computed audio-analysis sample.
///
/// The sample is a value snapshot. It does not retain audio buffers or any
/// connection to the host's audio device.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioAnalysisSample {
    timestamp_ms: f64,
    envelope: f64,
    bands: FrequencyBands,
}

impl AudioAnalysisSample {
    /// Creates a sample with a finite, non-negative monotonic timestamp and
    /// normalized envelope and frequency-band values.
    ///
    /// The timestamp is expressed in milliseconds and must share a clock
    /// domain with the value later supplied to is_fresh_at.
    ///
    /// Returns AudioSampleError::InvalidTimestamp for a non-finite or
    /// negative timestamp, or AudioSampleError::InvalidNormalizedValue
    /// when the envelope is outside 0..=1 or is non-finite.
    pub fn new(
        timestamp_ms: f64,
        envelope: f64,
        bands: FrequencyBands,
    ) -> Result<Self, AudioSampleError> {
        if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
            return Err(AudioSampleError::InvalidTimestamp);
        }
        if !is_normalized(envelope) {
            return Err(AudioSampleError::InvalidNormalizedValue);
        }
        Ok(Self {
            timestamp_ms,
            envelope,
            bands,
        })
    }

    /// Returns the host-defined monotonic timestamp in milliseconds.
    #[must_use]
    pub const fn timestamp_ms(self) -> f64 {
        self.timestamp_ms
    }

    /// Returns the normalized audio envelope.
    #[must_use]
    pub const fn envelope(self) -> f64 {
        self.envelope
    }

    /// Returns the normalized frequency-band levels.
    #[must_use]
    pub const fn bands(self) -> FrequencyBands {
        self.bands
    }

    /// Returns whether this sample is fresh at now_ms.
    ///
    /// Both timestamps must use the same host-defined monotonic clock domain.
    /// A non-finite or negative time/age, a timestamp in the future, or a
    /// sample older than max_age_ms returns false. A sample exactly
    /// max_age_ms old is considered fresh.
    #[must_use]
    pub fn is_fresh_at(self, now_ms: f64, max_age_ms: f64) -> bool {
        if !now_ms.is_finite()
            || now_ms < 0.0
            || !max_age_ms.is_finite()
            || max_age_ms < 0.0
            || now_ms < self.timestamp_ms
        {
            return false;
        }
        now_ms - self.timestamp_ms <= max_age_ms
    }
}

/// Maps a normalized input into an inclusive parameter range.
///
/// The input must be finite and in 0..=1. Both bounds must be finite, and
/// minimum must not exceed maximum. Equal bounds are valid and always
/// produce that bound. Returns None when any precondition is not met.
#[must_use]
pub fn map_normalized(value: f64, minimum: f64, maximum: f64) -> Option<f64> {
    if !is_normalized(value) || !minimum.is_finite() || !maximum.is_finite() || minimum > maximum {
        return None;
    }
    Some((minimum * (1.0 - value) + maximum * value).clamp(minimum, maximum))
}

fn is_normalized(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

#[cfg(test)]
mod tests {
    use super::{map_normalized, AudioAnalysisSample, AudioSampleError, FrequencyBands};

    fn bands() -> FrequencyBands {
        FrequencyBands {
            low: 0.2,
            mid: 0.5,
            high: 0.8,
        }
    }

    #[test]
    fn accepts_normalized_analysis_values() {
        let sample = AudioAnalysisSample::new(12.0, 0.75, bands());
        assert_eq!(sample.map(|value| value.envelope()), Ok(0.75));
        assert_eq!(sample.map(|value| value.bands().mid()), Ok(0.5));
    }

    #[test]
    fn rejects_invalid_timestamps_and_levels() {
        assert_eq!(
            AudioAnalysisSample::new(f64::NAN, 0.5, bands()).err(),
            Some(AudioSampleError::InvalidTimestamp)
        );
        assert_eq!(
            AudioAnalysisSample::new(-1.0, 0.5, bands()).err(),
            Some(AudioSampleError::InvalidTimestamp)
        );
        assert_eq!(
            AudioAnalysisSample::new(1.0, 1.1, bands()).err(),
            Some(AudioSampleError::InvalidNormalizedValue)
        );
        assert_eq!(
            FrequencyBands::new(0.0, f64::INFINITY, 1.0).err(),
            Some(AudioSampleError::InvalidNormalizedValue)
        );
    }

    #[test]
    fn freshness_is_deterministic_and_rejects_future_or_stale_samples() {
        let sample = AudioAnalysisSample {
            timestamp_ms: 100.0,
            envelope: 0.5,
            bands: bands(),
        };
        assert!(sample.is_fresh_at(125.0, 25.0));
        assert!(!sample.is_fresh_at(125.1, 25.0));
        assert!(!sample.is_fresh_at(99.0, 25.0));
        assert!(!sample.is_fresh_at(125.0, f64::NAN));
    }

    #[test]
    fn maps_normalized_values_into_parameter_ranges() {
        assert_eq!(map_normalized(0.5, 10.0, 30.0), Some(20.0));
        assert_eq!(map_normalized(0.0, -1.0, 1.0), Some(-1.0));
        assert_eq!(map_normalized(1.0, -1.0, 1.0), Some(1.0));
        assert_eq!(map_normalized(1.1, 0.0, 1.0), None);
        assert_eq!(map_normalized(0.5, 2.0, 1.0), None);
        assert_eq!(map_normalized(0.5, -f64::MAX, f64::MAX), Some(0.0));
    }
}
