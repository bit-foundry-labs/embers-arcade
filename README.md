# Embers Arcade

Independent Rust-first emulation and real-time systems research. Embers Kernel remains upstream; no fork or kernel changes are required.

## EA-001: portable interpreter

The portable core implements CHIP-8 arithmetic, conditional skips, jumps, and checked subroutine calls/returns. Display, index/memory operations, input, random bytes and timers are pending. It is not yet a playable emulator. No external dependencies or commercial ROMs.

Run `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings`.

Next: complete data transfer and display, explicit timer ticks, deterministic input and random source, compatibility profiles, and conformance tests. Then add Linux and eventually Embers host adapters. See [research charter](research/CHARTER.md).
