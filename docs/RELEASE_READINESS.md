# KATANG 1.0 release readiness

This checklist is a maintainer gate for a future `1.0.0` release. It records
what repository automation currently verifies and what still requires explicit
human review or hardware evidence. A green CI run is necessary, but it is not
by itself a 1.0 stability decision.

KATANG is currently a pre-1.0 Rust 2024 workspace. The workspace manifest is
the source of truth for its current version, edition, and MSRV.

## Current automated validation

The root CI workflow currently defines the following checks:

- [ ] Rust 1.85 MSRV formatting, workspace check, tests, and doctests.
- [ ] Stable-toolchain formatting and Clippy with warnings denied.
- [ ] Workspace tests and doctests on Linux, Windows, and macOS.
- [ ] Workspace check and rustdoc generation.
- [ ] Compilation of scheduler, CPU-renderer, and typed-sampling benchmarks.
- [ ] WebAssembly adapter tests, release build, and headless browser integration.
- [ ] Android adapter tests, target check, and Clippy.
- [ ] iOS adapter tests, target check, and Clippy.
- [ ] Dependency advisory, license/source policy, and unused-dependency checks.

The workflow definitions are authoritative for the exact commands and target
coverage. Re-check them before each release; this list is a review aid, not a
replacement for the workflow.

## Required evidence before 1.0

### Public API and compatibility

- [ ] Review every published workspace crate's documented public API.
- [ ] Review public struct construction, trait contracts, error variants,
  validation rules, timing semantics, and lifecycle behavior for compatibility.
- [ ] Identify APIs that remain experimental, underspecified, or unsupported.
- [ ] Confirm migration notes exist for any intentional breaking changes.
- [ ] Confirm release-plz version and changelog changes match the intended
  compatibility decision.

Follow [API_STABILITY.md](../API_STABILITY.md). Do not infer API stability from
crate publication, elapsed time, or successful CI.

### Performance baselines

- [ ] Capture scheduler tick results at 100, 1,000, and 10,000 animations.
- [ ] Capture CPU renderer results at 10, 100, and 500 rectangles on the
  documented 640x360 target.
- [ ] Capture scalar/Point2 interpolation and tween sampling results.
- [ ] Record CPU/device model, operating system, Rust/Cargo versions, build
  profile, power conditions, workload, and raw output with each baseline.
- [ ] Repeat measurements on the same environment before making performance
  comparisons. Do not turn machine-specific observations into universal
  performance claims or CI thresholds without a separate design decision.

Use the benchmark commands and workload descriptions in
[DEVELOPMENT.md](../DEVELOPMENT.md). CI compiles the benchmark targets; it does
not capture or certify performance numbers.

### Platform support and hardware validation

- [ ] Keep platform support claims aligned with
  [docs/PLATFORM_INTEGRATION.md](PLATFORM_INTEGRATION.md).
- [ ] Complete Android GLES physical-device validation and attach the device,
  OS, renderer, build, and four-fixture report to
  [issue #108](https://github.com/rjaysolamo/Katang/issues/108).
- [ ] Complete iOS Metal physical-device validation and attach the device,
  OS, build, and eight-fixture report to
  [issue #109](https://github.com/rjaysolamo/Katang/issues/109).
- [ ] Keep cross-compilation, host tests, and emulator output distinct from
  physical-device evidence.
- [ ] Document unsupported targets, backend limitations, and any device-
  specific differences without implying universal GPU parity.

### Release process

- [ ] Confirm the workspace version and all crate manifests are aligned.
- [ ] Review the generated release-plz PR, changelogs, dependency versions,
  and publication order before merging it.
- [ ] Confirm the release workflow passes formatting, Clippy, tests, workspace
  check, and package validation with the lockfile.
- [ ] Confirm the tag version matches the workspace version.
- [ ] Review the final tag, source archive, published crate metadata, and
  release notes after publication.
- [ ] Record the exact commit, toolchain, CI run, and release artifacts.

## Release decision

A maintainer should approve 1.0 only after the API, compatibility, performance,
platform, and release-process gates above have been reviewed. Any unmet item
must be explicitly accepted as a documented limitation with a named owner and
follow-up issue; it must not be silently treated as complete.

This checklist does not authorize new platform claims, API stability promises,
performance claims, or a release by itself.
