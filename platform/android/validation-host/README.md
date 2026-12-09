# KATANG Android GLES validation host

This small Rust-only Android `NativeActivity` packages the existing
`platform/android` adapter into a launchable APK. It is a diagnostic harness,
not a production application.

## Build

Requirements:

- Android SDK Platform-Tools (`adb`).
- Android NDK 27.2 or compatible.
- Rust stable and the `aarch64-linux-android` target.
- `cargo-apk`.

From the repository root:

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk --locked
cd platform/android/validation-host
cargo apk build --target aarch64-linux-android --lib
```

The generated APK is written under this package's Cargo target directory in
`debug/apk/`.

## Install and run

Connect a physical Android device with USB debugging enabled and verify it is
authorized:

```sh
adb devices -l
```

Install the generated APK (adjust the path if your Cargo target directory is
configured elsewhere):

```sh
adb install -r target/debug/apk/katang-gles-validation.apk
```

Launch **KATANG GLES Validation** from the device's app launcher. The app
creates the EGL/GLES renderer when Android provides a native window. Tap the
screen once to explicitly run the four parity fixtures.

The suite uses synchronous framebuffer readback. It runs on the NativeActivity
thread after input dispatch returns; it is never called from a Choreographer
callback.

## Collect results

Start log capture before tapping the screen:

```sh
adb logcat -c
adb logcat -s KATANG_VALIDATION
```

The host prints build version, target architecture, physical-pixel target
dimensions, tolerance, and one result line per parity case. It ends with
`KATANG_VALIDATION run=finished pass=true` only when every case passes.

Capture device context separately:

```sh
adb shell getprop ro.product.manufacturer
adb shell getprop ro.product.model
adb shell getprop ro.build.version.release
adb shell getprop ro.build.version.sdk
adb shell dumpsys SurfaceFlinger | grep -i GLES
```

Record the device model, Android version/API level, GLES renderer information
when available, target dimensions, tolerance, and complete per-case output
with the issue or pull request.

## Validation limits

Host tests verify request gating and lifecycle orchestration only. Android
cross-compilation and APK packaging do not prove that a physical GPU passes
the parity fixtures. Physical-device execution is still required. Do not
increase the default per-channel tolerance of 1 merely to hide a mismatch.
