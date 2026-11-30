# EA-001 validation audit

## Scope
Reviewed interpreter and proposed semantics at 755d6808639d76f2e2a655c4900fef37def8c8d5. That head passed Rust validation (run 46346885471). Subsequent replay tests, license and this audit require fresh CI.

## Findings
- All instruction families in the portable contract are represented, except deliberately excluded native 0nnn calls and Dxy0 extensions. This is a source inspection, not proof of historical compatibility.
- Checked fetch/next PC, stack bounds, checked index arithmetic, and full sprite/transfer spans prevent identified out-of-range guest accesses. Mutating data, timers and display paths validate their fall-through PC first. Fault atomicity is now tested across representative instruction families.
- Key wait can change internal wait state without retiring an instruction; tick and input events are explicit state changes. No host clock, entropy source, graphics API or unsafe code is used. Host must not mutate public PC/registers during a pending wait; consider private state and read-only inspection API before exposing an adapter to untrusted callers.
- New synthetic replay compares memory, registers, PC, I, timers, framebuffer, draw permission, key levels and pending wait, and stack at each event. Explicit expected outcomes and final register/memory/framebuffer values guard against two identical but incorrect executions. This is same-build repeatability evidence, not cross-platform or independent conformance proof.
- Historical gaps remain: VIP font layout and precise key, vblank and audio timing; no audio output. I overflow and address handling are deliberate portable safety choices. No game compatibility or performance claims.

## Independent conformance plan
Upstream: https://github.com/Timendus/chip8-test-suite (GPLv3, as stated in upstream README). Use separately acquired ROMs as external test inputs; do not vendor or link upstream code, redistribute ROMs, or assume the Apache-2.0 project license covers them. Check individual provenance and license notices at the exact selected release/commit. Record commit, ROM SHA-256, profile, instruction/tick budget, input/random trace, expected output and actual result.

Sequence: CHIP-8 splash and IBM logo (rendering); Corax+ and flags (instruction semantics); quirks in CHIP-8 mode; keypad with explicit press/release trace; beep test only once audio signaling and its target semantics are specified. Verify result interpretation against the upstream documentation; a completed instruction budget alone is not a passing test. Record discrepancies, timeouts and unsupported cases. A bounded host runner and reproducible output capture are required before execution. No independent ROM has been run yet.

## Review gate
Fresh CI on final head; review regression vectors and project-specific semantics; no kernel changes. After approval, merge only the scoped portable core and track external conformance and host adapter as separate work. Do not mark EA-001 fully complete until its independent conformance gate is satisfied.
