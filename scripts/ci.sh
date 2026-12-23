#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/12/22 12:36:58.566491
#+ Revised: 	2026/12/23 21:48:26.188474
# ------------------------------------------------------------------------------

# The checks CI runs (.github/workflows/ci.yml and release.yml call this script), and the same ones to run
# on this PC before a push: `bash scripts/ci.sh` from the repository root (Git Bash on Windows). The order is
# CI's: formatting, Clippy with warnings as errors, the tests of every crate, and cargo audit (known
# vulnerabilities in Cargo.lock). CI's setup (the Rust toolchain, cargo-audit's install) stays in the workflow;
# cargo-audit must be on PATH here: cargo install cargo-audit --version 0.22.2 --locked.
# The installer is built and tested by .github/workflows/release.yml: its test refuses to run where Reixa is installed.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

if ! command -v cargo-audit >/dev/null 2>&1; then
    echo "ci.sh: cargo-audit is not on PATH: cargo install cargo-audit --version 0.22.2 --locked" >&2
    exit 1
fi

# --locked: the committed Cargo.lock, as it is. The toolchain comes from rust-toolchain.toml.
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo audit
echo "ci.sh: all checks passed"
