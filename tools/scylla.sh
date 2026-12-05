#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

usage() {
    cat <<'USAGE'
Scylla developer tooling

Usage: ./tools/scylla.sh <command>

Commands:
  fmt               Format the workspace
  check             Run formatting, Clippy, tests, docs, and compile checks
  test              Run workspace unit, integration, and documentation tests
  lint              Run Clippy with warnings denied
  docs              Build Rust API documentation
  wasm              Build the WebAssembly binding (requires wasm32-unknown-unknown)
  security          Run cargo-audit, cargo-deny, and cargo-machete (install separately)
  example           Run the typed tween example
  scheduler-example Run the multi-animation scheduler example
  spring-example    Run the analytical spring example
  help              Show this help

Examples:
  ./tools/scylla.sh check
  ./tools/scylla.sh example
  ./tools/scylla.sh scheduler-example
  ./tools/scylla.sh spring-example
  ./tools/scylla.sh wasm
USAGE
}

command="${1:-help}"
case "$command" in
    fmt)
        cargo fmt --all
        ;;
    check)
        cargo fmt --all -- --check
        cargo clippy --workspace --all-targets --all-features -- -D warnings
        cargo test --workspace --all-targets --all-features
        cargo test --workspace --doc
        cargo check --workspace --all-targets --all-features
        cargo doc --workspace --no-deps
        ;;
    test)
        cargo test --workspace --all-targets --all-features
        cargo test --workspace --doc
        ;;
    lint)
        cargo clippy --workspace --all-targets --all-features -- -D warnings
        ;;
    docs)
        cargo doc --workspace --no-deps
        ;;
    wasm)
        cargo build -p scylla-wasm --target wasm32-unknown-unknown --release
        ;;
    security)
        for tool in cargo-audit cargo-deny cargo-machete; do
            if ! command -v "$tool" >/dev/null 2>&1; then
                printf 'Missing %s. Install it with: cargo install %s --locked\n' "$tool" "${tool#cargo-}"
                exit 1
            fi
        done
        cargo audit
        cargo deny check
        cargo machete
        ;;
    example)
        cargo run -p scylla-tween --example basic_tween
        ;;
    scheduler-example)
        cargo run -p scylla-scheduler --example basic_scheduler
        ;;
    spring-example)
        cargo run -p scylla-spring --example basic_spring
        ;;
    help|-h|--help)
        usage
        ;;
    *)
        printf 'Unknown command: %s\n\n' "$command" >&2
        usage >&2
        exit 2
        ;;
esac
