# External ROM smoke validation

Inputs: Timendus CHIP-8 test suite v4.2, https://github.com/Timendus/chip8-test-suite/tree/v4.2. The suite is GPLv3; upstream documents that the older IBM logo has uncertain original authorship. We use externally fetched binaries only as guest test inputs, not as linked code, and do not commit or redistribute ROMs. Review any separate redistribution rights before changing that policy.

| File | SHA-256 | Git blob SHA |
| --- | --- | --- |
| bin/1-chip8-logo.ch8 | 15f7fb887ea4cb8e40615bb20b0cfd993ef55ca84c535c8c8f3fafa8bf129724 | 19c5cf30f469f86fce62351b46c5a68454d93429 |
| bin/2-ibm-logo.ch8 | 00072a250d2f7ccaa3ecc0182bac73e63c168abab96d7ea2df5eba6a4da49067 | 677f227f03beb6243aa91d9fafcf576690eb66d0 |

Each run uses the portable VIP-inspired profile, 120 virtual ticks, 20 step slots per tick, seed 42, no keypad events. These are bounded execution settings, not an estimate of native CPU speed. The upstream reference describes completion after 39 and 20 retired cycles respectively; our vblank model may spread those instructions over multiple virtual ticks.

Workflow downloads and validates hashes, runs each program twice, compares output and reports byte-for-byte, checks PBM dimensions and lit pixels, and prints ASCII frames for human review. ROM and framebuffer files remain ephemeral. A green workflow is only evidence of successful bounded execution, nonempty display output and repeatability. Compare rendered pixels with the upstream screenshot for the same release/version and verify the guest reaches its intended terminal loop before recording independent conformance as passed.

Expected: recognizable CHIP-8 splash and IBM logo respectively. Next: record the run URL, hashes, output comparison, limitations and exact revision; then extend to Corax+ and flags. Keypad and quirks require scripted input or explicit test configuration.

Status: workflow proposed; no independent execution or screenshot comparison recorded yet.
