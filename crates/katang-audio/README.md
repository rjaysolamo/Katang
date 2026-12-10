# katang-audio

Typed, renderer-independent audio-analysis inputs for KATANG.

The host owns audio capture, playback, DSP, and clock synchronization. This crate accepts already-computed normalized samples and exposes deterministic freshness checks and parameter mapping. It does not access microphones, create threads, own a clock, or depend on a platform audio API.

## Sample input

```rust
use katang_audio::{AudioAnalysisSample, FrequencyBands};

let bands = FrequencyBands::new(0.8, 0.4, 0.2)?;
let sample = AudioAnalysisSample::new(1_000.0, 0.75, bands)?;

assert!(sample.is_fresh_at(1_016.0, 50.0));
# Ok::<(), katang_audio::AudioSampleError>(())
```

Timestamps and maximum age are expressed in the same host-defined monotonic millisecond clock domain. Samples from the future, invalid timestamps, and stale samples are not considered fresh. Envelope and frequency-band values must be finite and normalized to the inclusive range 0..=1.

Use map_normalized to map a validated normalized value into an animation parameter range. The host remains responsible for sampling the animation clock and applying the mapped value to its chosen tween or visual property.
