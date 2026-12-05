# Using Scylla

Scylla is a renderer-independent Rust animation engine. Your application owns the frame loop; Scylla owns deterministic animation progress, easing, typed interpolation, and scheduling.

## Requirements

- Rust stable (the repository's rust-toolchain.toml installs rustfmt, Clippy, and the WebAssembly target).
- Cargo.
- Bash only if you want to use the optional tools/scylla.sh helper.

## Run the examples

From the repository root:

```bash
cargo run -p scylla-tween --example basic_tween
cargo run -p scylla-scheduler --example basic_scheduler
cargo run -p scylla-spring --example basic_spring
```

Or use the project helper:

```bash
bash tools/scylla.sh example
bash tools/scylla.sh scheduler-example
```

## Add Scylla to a Rust application

Add the crates you need to your application's Cargo.toml:

```toml
[dependencies]
scylla-core = "0.1"
scylla-easing = "0.1"
scylla-interpolate = "0.1"
scylla-tween = "0.1"
scylla-scheduler = "0.1"
scylla-spring = "0.1"
```

The crates are published independently when releases are available. Until then, use Git dependencies pinned to a release tag or commit, or use local path dependencies while developing in the workspace.

## Create and sample a tween

```rust
use scylla_core::AnimationConfig;
use scylla_easing::Ease;
use scylla_tween::Tween;

let mut x = Tween::new(0.0_f64, 320.0, AnimationConfig::new(500.0))
    .with_ease(Ease::OutCubic);

x.play(0.0);

// Call this from your platform's frame callback.
// Pass elapsed monotonic milliseconds, not wall-clock time.
if let Some(frame) = x.tick(16.67) {
    println!("x = {}", frame.value);
}
```

The host must call tick on each frame while the animation is active. Apply frame.value to the platform renderer (DOM, native view, Canvas, or GPU). Scylla deliberately does not touch UI objects.

## Schedule multiple animations

Create one Scheduler for a single animation type. The scheduler assigns scheduler-scoped stable handles so the host can play, pause, resume, cancel, reset, inspect, or remove individual animations.

```rust
use scylla_core::AnimationConfig;
use scylla_easing::Ease;
use scylla_scheduler::Scheduler;
use scylla_tween::Tween;

let mut scheduler = Scheduler::new();

let position = scheduler.add(
    Tween::new(0.0_f64, 320.0, AnimationConfig::new(500.0))
        .with_ease(Ease::OutCubic),
)?;
let opacity = scheduler.add(
    Tween::new(0.0_f64, 1.0, AnimationConfig::new(250.0))
        .with_ease(Ease::OutSine),
)?;

scheduler.play(&position, 0.0)?;
scheduler.play(&opacity, 0.0)?;

// Call once per platform frame with one shared monotonic timestamp.
scheduler.tick(16.67, |handle, frame| {
    if handle == &position {
        println!("position = {}", frame.value);
    } else if handle == &opacity {
        println!("opacity = {}", frame.value);
    }
});

// Call after consuming the final frames to release completed entries.
scheduler.remove_finished();
```

### Scheduler lifecycle

- add registers an animation and returns a stable AnimationHandle.
- play, pause, resume, cancel, and reset target one handle.
- play_all, pause_all, resume_all, cancel_all, and reset_all apply lifecycle operations to every registered animation.
- state reads an animation's lifecycle state.
- tick advances all entries with one timestamp and invokes the callback for each produced frame.
- remove returns ownership of one animation.
- remove_finished removes completed and cancelled entries.
- Handles are scoped to their creating scheduler and are not reused during its lifetime. Handles from another scheduler are rejected, even when local IDs match.
- A non-finite timestamp is ignored. Use a monotonic clock, never wall-clock time.
- The frame callback must not attempt to mutate the scheduler while it is being ticked.

The scheduler does not create a thread, own a frame clock, or access browser/mobile APIs. Implement scylla_core::AnimationDriver to schedule another renderer-independent animation type. A scheduler is homogeneous; use separate schedulers for different animation types.

## Spring physics

The scylla-spring crate provides a physically-based alternative to duration-based tweens. SpringConfig accepts mass, stiffness, and damping coefficients. A spring is considered settled when both its distance from the target and its velocity fall below configurable thresholds.

The solver uses the closed-form damped oscillator equations for underdamped, critically damped, and overdamped motion. This makes samples independent of frame rate for the same monotonic timestamp. Supported built-in values are f32, f64, and Point2. Custom values can implement SpringValue.

```rust
use scylla_spring::{Spring, SpringConfig};

let config = SpringConfig::new(1.0, 170.0, 26.0)?;
let mut spring = Spring::new(0.0_f64, 320.0, config)?;
spring.play(0.0);

// Sample using the monotonic timestamp from your host frame loop.
if let Some(frame) = spring.tick(16.67) {
    println!("position: {}, velocity: {}", frame.value, frame.velocity);
}

// Retarget without resetting the current position or velocity.
spring.set_target(640.0, 16.67)?;
```

Spring implements scylla_core::AnimationDriver, so it can also be registered in scylla-scheduler. Call pause/resume with monotonic timestamps. reset returns to the initial position and zero velocity.

## Easing catalogue

Available curves include Linear, In/Out/InOut Quad, Cubic and Quart, OutSine, InOutSine, In/Out/InOutBack, OutExpo, OutElastic, and OutBounce.

Back, elastic, and bounce curves can overshoot or reverse direction. Do not clamp their output if you want the full motion effect. For properties that must stay in a strict range (such as opacity), clamp at the rendering boundary.

## Lifecycle

```rust
x.play(timestamp_ms);
x.pause(timestamp_ms);
x.resume(timestamp_ms);
x.cancel();
x.reset();
```

Timestamps must come from a monotonic clock. In a browser, use the timestamp supplied by requestAnimationFrame; in native applications, use the platform's monotonic frame clock. Never use wall-clock time.

## WebAssembly

Install the target if it is not already installed:

```bash
rustup target add wasm32-unknown-unknown
bash tools/scylla.sh wasm
```

This validates the WASM crate build. A JavaScript package, browser frame driver, DOM adapter, and production browser integration are not included yet.

## Developer tooling

```bash
bash tools/scylla.sh help
bash tools/scylla.sh check
bash tools/scylla.sh test
bash tools/scylla.sh lint
bash tools/scylla.sh docs
bash tools/scylla.sh wasm
bash tools/scylla.sh security
```

Install optional security tools once:

```bash
cargo install cargo-audit --locked
cargo install cargo-deny --locked
cargo install cargo-machete --locked
```

See DEVELOPMENT.md for what each check validates and CONTRIBUTING.md for project standards.
