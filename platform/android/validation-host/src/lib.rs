//! Minimal NativeActivity host for physical-device GLES parity validation.
//!
//! The diagnostic suite is started only after an explicit screen tap. Its
//! synchronous framebuffer readback never runs from a Choreographer callback.

#[derive(Debug, Default, PartialEq, Eq)]
struct DiagnosticState {
    window_available: bool,
    requested: bool,
}

impl DiagnosticState {
    fn set_window_available(&mut self, available: bool) {
        self.window_available = available;
        if !available {
            self.requested = false;
        }
    }

    fn request(&mut self) -> bool {
        if !self.window_available {
            return false;
        }
        self.requested = true;
        true
    }

    fn take_request(&mut self) -> bool {
        if !self.window_available || !self.requested {
            return false;
        }
        self.requested = false;
        true
    }
}

#[cfg(target_os = "android")]
mod android_host {
    use std::time::Duration;

    use android_activity::{
        input::{InputEvent, MotionAction},
        AndroidApp, InputStatus, MainEvent, PollEvent,
    };
    use katang_android::{GlesRenderer, NativeWindow};
    use katang_visual::Color;

    use super::DiagnosticState;

    const PARITY_TOLERANCE: u8 = 1;

    /// Android NativeActivity entry point provided by android-activity.
    #[unsafe(no_mangle)]
    pub fn android_main(app: AndroidApp) {
        let mut renderer: Option<GlesRenderer> = None;
        let mut diagnostic = DiagnosticState::default();
        let mut destroyed = false;

        eprintln!(
            "KATANG_VALIDATION started version={} arch={} target_os=android",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH
        );
        eprintln!("KATANG_VALIDATION action=touch_screen_to_run_parity_suite");

        while !destroyed {
            app.poll_events(Some(Duration::from_millis(250)), |event| match event {
                PollEvent::Main(MainEvent::InitWindow { .. }) => {
                    attach_window(&app, &mut renderer, &mut diagnostic);
                }
                PollEvent::Main(MainEvent::TerminateWindow { .. }) => {
                    diagnostic.set_window_available(false);
                    drop(renderer.take());
                    eprintln!("KATANG_VALIDATION window=detached");
                }
                PollEvent::Main(MainEvent::WindowResized { .. }) => {
                    if let Some(active) = renderer.as_mut() {
                        if let Err(error) = active.resize() {
                            eprintln!("KATANG_VALIDATION resize=failed error={error}");
                        }
                    }
                }
                PollEvent::Main(MainEvent::Pause) => {
                    if let Some(active) = renderer.as_mut() {
                        if let Err(error) = active.suspend() {
                            eprintln!("KATANG_VALIDATION suspend=failed error={error}");
                        }
                    }
                }
                PollEvent::Main(MainEvent::Resume { .. }) => {
                    if let Some(active) = renderer.as_mut() {
                        if let Err(error) = active.resume() {
                            eprintln!("KATANG_VALIDATION resume=failed error={error}");
                        }
                    }
                }
                PollEvent::Main(MainEvent::InputAvailable) => {
                    match app.input_events_iter() {
                        Ok(mut events) => loop {
                            let read = events.next(|input| match input {
                                InputEvent::MotionEvent(motion)
                                    if motion.action() == MotionAction::Down =>
                                {
                                    if diagnostic.request() {
                                        InputStatus::Handled
                                    } else {
                                        InputStatus::Unhandled
                                    }
                                }
                                _ => InputStatus::Unhandled,
                            });
                            if !read {
                                break;
                            }
                        },
                        Err(error) => {
                            eprintln!("KATANG_VALIDATION input=failed error={error:?}");
                        }
                    }
                }
                PollEvent::Main(MainEvent::Destroy) => {
                    diagnostic.set_window_available(false);
                    drop(renderer.take());
                    destroyed = true;
                }
                _ => {}
            });

            if destroyed {
                break;
            }

            if diagnostic.take_request() {
                if let Some(active) = renderer.as_mut() {
                    run_parity_suite(active);
                } else {
                    eprintln!("KATANG_VALIDATION result=skipped reason=no_active_renderer");
                }
            }
        }
    }

    fn attach_window(
        app: &AndroidApp,
        renderer: &mut Option<GlesRenderer>,
        diagnostic: &mut DiagnosticState,
    ) {
        let Some(window) = app.native_window() else {
            eprintln!("KATANG_VALIDATION window=unavailable");
            diagnostic.set_window_available(false);
            return;
        };

        // SAFETY: AndroidApp returns an owned NativeWindow only while the
        // InitWindow event is active. The pointer remains valid during this
        // call, and KATANG acquires its own reference before this value drops.
        let acquired = unsafe { NativeWindow::acquire(window.ptr().as_ptr()) };
        let acquired = match acquired {
            Ok(window) => window,
            Err(error) => {
                diagnostic.set_window_available(false);
                eprintln!("KATANG_VALIDATION window_acquire=failed error={error}");
                return;
            }
        };

        let result = match renderer.as_mut() {
            Some(active) => active.replace_window(acquired),
            None => match GlesRenderer::new(acquired) {
                Ok(active) => {
                    *renderer = Some(active);
                    Ok(())
                }
                Err(error) => Err(error),
            },
        };

        match result {
            Ok(()) => {
                diagnostic.set_window_available(true);
                if let Some(active) = renderer.as_mut() {
                    if let Err(error) = active.clear(Color::BLACK) {
                        eprintln!("KATANG_VALIDATION initial_clear=failed error={error}");
                    } else if let Err(error) = active.present() {
                        eprintln!("KATANG_VALIDATION initial_present=failed error={error}");
                    }
                    let size = active.size();
                    eprintln!(
                        "KATANG_VALIDATION window=ready width={} height={}",
                        size.width, size.height
                    );
                }
                eprintln!("KATANG_VALIDATION action=touch_screen_to_run_parity_suite");
            }
            Err(error) => {
                diagnostic.set_window_available(false);
                eprintln!("KATANG_VALIDATION renderer=failed error={error}");
            }
        }
    }

    fn run_parity_suite(renderer: &mut GlesRenderer) {
        let size = renderer.size();
        eprintln!(
            "KATANG_VALIDATION run=started version={} arch={} width={} height={} tolerance={}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH,
            size.width,
            size.height,
            PARITY_TOLERANCE
        );

        match renderer.run_parity_suite(PARITY_TOLERANCE) {
            Ok(results) => {
                let mut all_passed = true;
                for result in results {
                    let report = result.report;
                    let passed = report.matches();
                    all_passed &= passed;
                    eprintln!(
                        "KATANG_VALIDATION case={} pass={} compared_pixels={} mismatched_pixels={} max_channel_delta={}",
                        result.name,
                        passed,
                        report.compared_pixels,
                        report.mismatched_pixels,
                        report.max_channel_delta
                    );
                }
                eprintln!("KATANG_VALIDATION run=finished pass={all_passed}");
            }
            Err(error) => {
                eprintln!("KATANG_VALIDATION run=failed error={error:?}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DiagnosticState;

    #[test]
    fn does_not_accept_a_diagnostic_request_without_a_window() {
        let mut state = DiagnosticState::default();
        assert!(!state.request());
        assert!(!state.take_request());
    }

    #[test]
    fn consumes_each_explicit_request_once() {
        let mut state = DiagnosticState::default();
        state.set_window_available(true);
        assert!(state.request());
        assert!(state.take_request());
        assert!(!state.take_request());
    }

    #[test]
    fn discards_pending_work_when_the_window_is_destroyed() {
        let mut state = DiagnosticState::default();
        state.set_window_available(true);
        assert!(state.request());
        state.set_window_available(false);
        assert!(!state.take_request());
    }
}
