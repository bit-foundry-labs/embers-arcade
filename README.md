# Embers Arcade

Independent Rust-first emulation and real-time systems research. Embers Kernel remains upstream; no fork or kernel changes are required.

## EA-001: portable interpreter

The portable core implements CHIP-8 arithmetic, conditional skips, jumps, checked subroutine calls/returns, index and memory transfer operations, BCD, and externally driven virtual timers. The core also supports font lookup, monochrome XOR sprite drawing and virtual vblank synchronization. The core supports ordered keypad events and explicitly supplied random bytes. Actual sound output and independent conformance validation are pending. It is not yet a playable emulator. No external dependencies or commercial ROMs.

Run `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings`.

Next: audit the implementation against the specification, add reproducible trace tests and independently validate compatibility. Then add Linux and eventually Embers host adapters. See [research charter](research/CHARTER.md).
