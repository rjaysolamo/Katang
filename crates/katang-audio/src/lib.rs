#![forbid(unsafe_code)]
//! Typed host-provided audio analysis inputs for deterministic animation.
//!
//! Audio capture, playback, DSP, and clock synchronization belong to the host.
//! This crate validates supplied analysis values and never owns an audio
//! device, thread, timer, or platform API.

/// Errors returned when an audio-analysis value is outside its valid domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSampleError {
    /// A timestamp must be finite and non-negative.
    InvalidTimestamp,
    /// An envelope or frequency-band value must be finite and within 0..=1.
    InvalidNormalizedValue,
}

/// Normalized low, mid, and high frequency-band levels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyBands {
    low: f64,
    mid: f64,
    high: f64,
}

impl FrequencyBands {
    /// Creates frequency-band levels in the inclusive range 0..=1.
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
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioAnalysisSample {
    timestamp_ms: f64,
    envelope: f64,
    bands: FrequencyBands,
}

impl AudioAnalysisSample {
    /// Creates a sample with a finite, non-negative monotonic timestamp and
    /// normalized envelope and frequency-band values.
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
    /// sample older than max_age_ms returns false.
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
/// Returns None when the input or range is non-finite, the input is outside
/// 0..=1, or the minimum exceeds the maximum.
#[must_use]
pub fn map_normalized(value: f64, minimum: f64, maximum: f64) -> Option<f64> {
    if !is_normalized(value)
        || !minimum.is_finite()
        || !maximum.is_finite()
        || minimum > maximum
    {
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
        assert_eq!(
            map_normalized(0.5, -f64::MAX, f64::MAX),
            Some(0.0)
        );
    }
}
