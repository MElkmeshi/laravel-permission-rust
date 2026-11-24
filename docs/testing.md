---
title: Testing
weight: 20
---

Run these checks from the repository root, including the bundled framework workspace:

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets --all-features
cargo test --locked --workspace --doc --all-features
cargo doc --locked --workspace --no-deps --all-features
cargo audit --deny warnings
```

Set `RUSTDOCFLAGS` to `-D warnings` for the documentation command. README and guide examples participate in doctests.

Check the minimum supported Rust version:

```sh
cargo +1.89.0 test --locked --workspace --all-targets --all-features
cargo +1.89.0 test --locked --workspace --doc --all-features
```

Install `cargo-audit` with `cargo install cargo-audit --locked`. The audit requires access to the RustSec advisory database. CI runs stable checks on Linux, macOS and Windows, with separate MSRV and security audit jobs on Linux.
