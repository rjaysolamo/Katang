# Android physical-device validation

This guide explains how to connect a real Android phone to a development
computer and run KATANG's GLES 3 CPU/GPU parity suite.

The parity suite is a **device-side diagnostic**, not a normal host unit test.
It needs a live Android native window, an EGL context, and a current GLES 3
context. The repository now includes a minimal Rust-only NativeActivity host
at [`validation-host/`](validation-host/). It packages the existing adapter
into a launchable APK and runs the suite after an explicit screen tap.
See [`validation-host/README.md`](validation-host/README.md) for build,
installation, launch, and log-capture commands.

## 1. What you need

- A physical Android device with OpenGL ES 3 support.
- Android 10 (API 29) or newer. The adapter uses
  `AChoreographer_postFrameCallback64`.
- A USB data cable and a development computer.
- Android SDK Platform-Tools (`adb`) and Android NDK.
- Rust 1.85 or newer, plus the `aarch64-linux-android` Rust target for
  a typical 64-bit ARM phone.
- An Android host application that links `platform/android` and forwards
  its native-window-created callback to KATANG.

An emulator can be useful for an initial smoke test, but record physical
hardware separately when reporting GPU parity.

## 2. Enable USB debugging on the phone

1. Open **Settings → About phone**.
2. Find **Build number** (sometimes under Software information).
3. Tap **Build number** seven times. Confirm the screen-lock prompt if asked.
4. Return to Settings and open **Developer options**.
5. Turn on **USB debugging**.
6. Connect the phone to the computer with a data-capable USB cable.
7. Unlock the phone. Accept the **Allow USB debugging?** prompt and select
   **Always allow from this computer** only if this is your trusted computer.

Menu names vary by Android manufacturer. If the phone only charges, change
the USB connection notification to a data/file-transfer mode and try another
cable or port.

## 3. Confirm that ADB can see the phone

Install Android SDK Platform-Tools and make sure `adb` is on your PATH.
Then run:

```sh
adb devices -l
```

Expected output includes one device with state `device`, for example:

```text
List of devices attached
R58M123456A    device product:... model:... device:...
```

If the state is `unauthorized`, unlock the phone and accept the debugging
prompt. If no device appears, reconnect the cable, check USB debugging, and
run:

```sh
adb kill-server
adb start-server
adb devices -l
```

Do not continue until the device state is `device`.

Optional wireless debugging (Android 11+): on the phone open
**Developer options → Wireless debugging**, pair the computer, then follow
the pairing address and port displayed by Android:

```sh
adb pair PHONE_IP:PAIRING_PORT
adb connect PHONE_IP:DEBUG_PORT
adb devices -l
```

Use the exact IP addresses and ports shown on the phone; the pairing and
connection ports are not necessarily the same.

## 4. Check the device and Rust build environment

Capture basic device information:

```sh
adb shell getprop ro.product.manufacturer
adb shell getprop ro.product.model
adb shell getprop ro.build.version.release
adb shell getprop ro.build.version.sdk
adb shell wm size
```

Install the Rust Android target:

```sh
rustup target add aarch64-linux-android
```

Set up the Android NDK using the SDK Manager or Android Studio. Configure
`ANDROID_NDK_HOME` to the installed NDK directory if your build environment
does not already provide it. For example, on macOS:

```sh
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/<installed-version>"
```

Replace `<installed-version>` with the actual directory name under
`$ANDROID_HOME/ndk`. Do not copy the example literally.

From the KATANG repository root, compile-check the Android adapter:

```sh
cargo check --manifest-path platform/android/Cargo.toml --target aarch64-linux-android
```

This confirms that the Rust adapter compiles for the selected Android target.
It does **not** install an app or run the parity suite on the phone.

## 5. Connect the Android app to the renderer

The host app owns the Android event loop and receives the native window from
Android (for example, through a NativeActivity `APP_CMD_INIT_WINDOW` event).
On the render/Looper thread:

1. Receive the live `ANativeWindow` pointer from the Android host.
2. Acquire a KATANG-owned reference with `NativeWindow::acquire`.
3. Create `GlesRenderer` from that window. This initializes EGL and makes a
   GLES 3 context current on the calling thread.
4. Keep the renderer on that same thread while the surface is alive.
5. When Android supplies a replacement native window, acquire the replacement
   and call `renderer.replace_window(new_window)`.
6. Drop the renderer on its owning thread before the host releases its native
   window.

The unsafe call below is an integration sketch. Only pass a live pointer
provided by Android, and keep the host's own window reference alive while
KATANG acquires its reference.

```rust,ignore
use katang_android::{GlesRenderer, NativeWindow};

// raw_window is the live ANativeWindow pointer supplied by the Android host.
let window = unsafe { NativeWindow::acquire(raw_window)? };
let mut renderer = GlesRenderer::new(window)?;

// Keep renderer on the thread where its EGL/GLES context was created.
```

Do not create the renderer on one thread and use or drop it on another.
Do not use a stale native-window pointer after Android reports that the
surface has been destroyed.

## 6. Run the CPU/GPU parity suite

Run the suite from an explicit debug/diagnostic action after the native window
and EGL/GLES context are ready. Do not run it from a Choreographer frame
callback: every case uses synchronous `glReadPixels`, which can block while
the GPU finishes rendering.

```rust,ignore
let tolerance = 1;
let results = renderer.run_parity_suite(tolerance)?;

for result in results {
    let report = result.report;
    println!(
        "case={} pass={} compared={} mismatched={} max_channel_delta={}",
        result.name,
        report.matches(),
        report.compared_pixels,
        report.mismatched_pixels,
        report.max_channel_delta,
    );
}
```

The four cases are:

- `fractional-rectangle`
- `alpha-blending`
- `target-clipping`
- `pixel-edge-coverage`

Start with a per-channel tolerance of **1**. Do not increase tolerance merely
to make a failing device pass. Investigate the case and maximum channel delta
first. A case passes only when `mismatched_pixels == 0`.

The suite draws and presents its diagnostic frames. Run it only when the app
can temporarily use the renderer's target for validation, not while showing
user content or during normal animation.

## 7. Capture logs and report results

In a second terminal, capture app logs while running the diagnostic action:

```sh
adb logcat -c
adb logcat
```

Filter by your app's log tag if the host app provides one. The parity API
returns structured results; the host app should log the error or each
`ParityResult` so the output can be collected from `adb logcat`.

Record the following with the results:

- phone manufacturer and model;
- Android release and API level;
- GLES vendor and renderer strings, when exposed by the host diagnostic app;
- render target width and height in physical pixels;
- tolerance used;
- each case's pass/fail state, compared pixel count, mismatched pixel count,
  and maximum channel delta;
- any EGL, GLES, or readback error.

The validation host does not currently expose a GLES vendor/renderer query.
Do not guess these values; capture them through a host-side graphics
diagnostic before treating them as recorded metadata.

To save a log capture to a file on the development computer:

```sh
adb logcat -d > katang-android-parity.log
```

## 8. Install and launch the host APK

The validation host packages the Rust adapter and its native libraries.
Build and install it using the commands in
[`validation-host/README.md`](validation-host/README.md). If you have already
built the APK, install its actual output path:

```sh
adb install -r /path/to/your-debug.apk
```

Launch **KATANG GLES Validation** from the device's app launcher and tap
the screen once to run the parity suite. The host logs each case using the
`KATANG_VALIDATION` tag. This diagnostic is run after input dispatch returns,
not from a Choreographer callback.

## 9. What counts as completion

A successful `cargo check` or host test is not physical GPU validation.
M10 device validation is complete only after the parity suite has been run
on real hardware and the report has been reviewed and recorded.

If a case fails, keep the original tolerance and attach the full device
metadata and per-case report to the relevant KATANG issue or pull request.
Do not mark physical-device parity as passed based only on emulator output,
host tests, or a successful APK installation.
