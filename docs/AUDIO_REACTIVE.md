# Audio-reactive input guide

The `katang-audio` crate accepts audio-analysis values computed by an application
and makes them safe to use as animation inputs. It is intentionally not an
audio engine.

## Data flow

1. The host captures audio and computes an envelope and low, mid, and high
   frequency-band levels.
2. The host timestamps the analysis using its monotonic clock.
3. The host constructs a validated `FrequencyBands` value and
   `AudioAnalysisSample`.
4. Before applying a sample, the host checks freshness with
   `is_fresh_at(now_ms, max_age_ms)`.
5. The host maps a normalized level to a property range with
   `map_normalized`, then supplies that value to an existing KATANG animation.

## Example

```rust
use katang_audio::{map_normalized, AudioAnalysisSample, FrequencyBands};

let bands = FrequencyBands::new(0.8, 0.3, 0.1)?;
let sample = AudioAnalysisSample::new(1_000.0, 0.65, bands)?;

if sample.is_fresh_at(1_016.0, 50.0) {
    let scale = map_normalized(sample.bands().low(), 1.0, 1.5)
        .ok_or("invalid animation parameter range")?;
    // Pass scale to the application's existing animation/property update.
    assert!((scale - 1.4).abs() <= f64::EPSILON);
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Contracts and limits

- Envelope and each band are finite values in the inclusive range 0.0..=1.0.
- Sample timestamps are finite, non-negative milliseconds from a host-owned
  monotonic clock.
- The timestamp supplied to `is_fresh_at` must use the same clock domain.
- Future samples and samples older than the caller's maximum age are rejected.
- The age boundary is inclusive: a sample exactly `max_age_ms` old is fresh.
- Band names are semantic labels supplied by the host; the crate does not
  prescribe crossover frequencies, FFT windows, smoothing, or DSP algorithms.
- Mapping rejects non-finite bounds, reversed bounds, and non-normalized input.
  Equal minimum and maximum values are valid.

## Ownership boundary

The host retains responsibility for microphone permissions, audio device
selection, capture, playback, buffering, DSP, clock synchronization, sample
cadence, and missing-data policy. The crate has no audio-device, platform,
thread, timer, or DSP dependency.

For API details, see the rustdoc for
[`katang_audio`](../crates/katang-audio/src/lib.rs).
