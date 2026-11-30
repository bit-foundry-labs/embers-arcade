# External ROM smoke validation

Inputs: Timendus CHIP-8 test suite v4.2, https://github.com/Timendus/chip8-test-suite/tree/v4.2. The suite is GPLv3; upstream documents that the older IBM logo has uncertain original authorship. We use externally fetched binaries only as guest test inputs, not as linked code, and do not commit or redistribute ROMs. Review any separate redistribution rights before changing that policy.

| File | SHA-256 | Git blob SHA |
| --- | --- | --- |
| bin/1-chip8-logo.ch8 | 15f7fb887ea4cb8e40615bb20b0cfd993ef55ca84c535c8c8f3fafa8bf129724 | 19c5cf30f469f86fce62351b46c5a68454d93429 |
| bin/2-ibm-logo.ch8 | 00072a250d2f7ccaa3ecc0182bac73e63c168abab96d7ea2df5eba6a4da49067 | 677f227f03beb6243aa91d9fafcf576690eb66d0 |

Each run uses the portable VIP-inspired profile, 120 virtual ticks, 20 step slots per tick, seed 42, no keypad events. These are bounded execution settings, not an estimate of native CPU speed. The upstream reference describes completion after 39 and 20 retired cycles respectively; our vblank model may spread those instructions over multiple virtual ticks.

Workflow downloads and validates hashes, runs each program twice, compares output and reports byte-for-byte, checks PBM dimensions and lit pixels, and prints ASCII frames for human review. ROM and framebuffer files remain ephemeral. A green workflow is only evidence of successful bounded execution, nonempty display output and repeatability. Compare rendered pixels with the upstream screenshot for the same release/version and verify the guest reaches its intended terminal loop before recording independent conformance as passed.

Expected: recognizable CHIP-8 splash and IBM logo respectively. Next: record the run URL, hashes, output comparison, limitations and exact revision; then extend to Corax+ and flags. Keypad and quirks require scripted input or explicit test configuration.

Status: bounded external smoke execution passed; reference-image conformance unresolved.

## First execution evidence

Head: 91965d70dcfde8883b42ef95cee87cff477813fc.
- Rust validation: https://github.com/bit-foundry-labs/embers-arcade/actions/runs/46353911231 (success).
- External smoke: https://github.com/bit-foundry-labs/embers-arcade/actions/runs/46353911400 (success).
- Splash: 120 ticks, 2229 slots, 2218 retirements, no random bytes or key wait; PBM SHA-256 25e11f011d5e8e76fe56cba88106ccc24e4fc54d804c6c571e7ce26715e6e54d.
- IBM: 120 ticks, 2324 slots, 2319 retirements, no random bytes or key wait; PBM SHA-256 7033f89db445e5f5a9fb634239e91957bda281cd1ae61bb83b49ab7e2ba0e1ff.
- Both ROM checksums, repeated output comparisons, and nonempty PBM checks passed.

### Reference comparison: unresolved
Visual comparison of CI ASCII frames with the v4.2 reference PNGs (pictures/chip-8-logo.png and pictures/ibm-logo.png) indicates differences. An ephemeral, independent minimal diagnostic decoder for the five/six relevant instruction families reproduced the displayed pixel patterns from the fetched ROM bytes; this is not independent full CHIP-8 emulation and does not establish the cause. Both retrieved ROM SHA-256 values were independently recomputed. The diagnostic reached self-jumps at 0x24e and 0x228 after 39 and 20 preceding instructions, respectively. The frame output is repeatable but the reference-image match remains unverified. Do not alter the emulator to fit an unexplained reference discrepancy.

Next: independently acquire release artifacts and verify provenance against the matching source and screenshots; compare normalized 64x32 reference pixels programmatically and record mismatch coordinates. Distinguish fixture/version problems from actual emulator errors. Keep the smoke workflow's narrow scope explicit. No browser prototype or further conformance claims until the discrepancy has been investigated.
