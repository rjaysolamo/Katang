# Using Scylla

Scylla is a renderer-independent Rust animation engine. Your application owns the frame loop; Scylla owns deterministic animation progress, easing, and typed interpolation.

## Requirements

- Rust stable (the repository's `rust-toolchain.toml` installs rustfmt, Clippy, and the WebAssembly target).
- Cargo.
- Bash only if you want to use the optional `tools/scylla.sh` helper.

## Run the example

From the repository root:

```bash
cargo run -p scylla-tween --example basic_tween
```

Or use the project helper:

```bash
bash tools/scylla.sh example
```

## Add Scylla to a Rust application

Add the crates you need to your application's `Cargo.toml`:

```toml
[dependencies]
scylla-core = "0.1"
scylla-easing = "0.1"
scylla-interpolate = "0.1"
scylla-tween = "0.1"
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

The host must call `tick` on each frame while the animation is active. Apply `frame.value` to the platform renderer (DOM, native view, Canvas, or GPU). Scylla deliberately does not touch UI objects.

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

Timestamps must come from a monotonic clock. In a browser, use the timestamp supplied by `requestAnimationFrame`; in native applications, use the platform's monotonic frame clock. Never use wall-clock time.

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

See [DEVELOPMENT.md](DEVELOPMENT.md) for what each check validates and [CONTRIBUTING.md](CONTRIBUTING.md) for project standards.
