# External ROM smoke validation

Inputs: Timendus CHIP-8 test suite v4.2, https://github.com/Timendus/chip8-test-suite/tree/v4.2. The suite is GPLv3; upstream documents that the older IBM logo has uncertain original authorship. We use externally fetched binaries only as guest test inputs, not as linked code, and do not commit or redistribute ROMs. Review any separate redistribution rights before changing that policy.

| File | SHA-256 | Git blob SHA |
| --- | --- | --- |
| bin/1-chip8-logo.ch8 | 15f7fb887ea4cb8e40615bb20b0cfd993ef55ca84c535c8c8f3fafa8bf129724 | 19c5cf30f469f86fce62351b46c5a68454d93429 |
| bin/2-ibm-logo.ch8 | 00072a250d2f7ccaa3ecc0182bac73e63c168abab96d7ea2df5eba6a4da49067 | 677f227f03beb6243aa91d9fafcf576690eb66d0 |

Each run uses the portable VIP-inspired profile, 120 virtual ticks, 20 step slots per tick, seed 42, no keypad events. These are bounded execution settings, not an estimate of native CPU speed. The upstream reference describes completion after 39 and 20 retired cycles respectively; our vblank model may spread those instructions over multiple virtual ticks.

Workflow downloads and validates hashes, runs each program twice, compares output and reports byte-for-byte, checks PBM dimensions and lit pixels, and prints ASCII frames for human review. ROM and framebuffer files remain ephemeral. A green workflow is only evidence of successful bounded execution, nonempty display output and repeatability. Compare rendered pixels with the upstream screenshot for the same release/version and verify the guest reaches its intended terminal loop before recording independent conformance as passed.

Expected: recognizable CHIP-8 splash and IBM logo respectively. Next: record the run URL, hashes, output comparison, limitations and exact revision; then extend to Corax+ and flags. Keypad and quirks require scripted input or explicit test configuration.

Status: both reference frame comparisons passed after color normalization; automated hash and terminal-PC gates added, awaiting CI.

## First execution evidence

Head: 91965d70dcfde8883b42ef95cee87cff477813fc.
- Rust validation: https://github.com/bit-foundry-labs/embers-arcade/actions/runs/46353911231 (success).
- External smoke: https://github.com/bit-foundry-labs/embers-arcade/actions/runs/46353911400 (success).
- Splash: 120 ticks, 2229 slots, 2218 retirements, no random bytes or key wait; PBM SHA-256 25e11f011d5e8e76fe56cba88106ccc24e4fc54d804c6c571e7ce26715e6e54d.
- IBM: 120 ticks, 2324 slots, 2319 retirements, no random bytes or key wait; PBM SHA-256 7033f89db445e5f5a9fb634239e91957bda281cd1ae61bb83b49ab7e2ba0e1ff.
- Both ROM checksums, repeated output comparisons, and nonempty PBM checks passed.

### Initial reference comparison (superseded by the resolution below)
Visual comparison of CI ASCII frames with the v4.2 reference PNGs (pictures/chip-8-logo.png and pictures/ibm-logo.png) indicates differences. An ephemeral, independent minimal diagnostic decoder for the five/six relevant instruction families reproduced the displayed pixel patterns from the fetched ROM bytes; this is not independent full CHIP-8 emulation and does not establish the cause. Both retrieved ROM SHA-256 values were independently recomputed. The diagnostic reached self-jumps at 0x24e and 0x228 after 39 and 20 preceding instructions, respectively. The frame output is repeatable but the reference-image match remains unverified. Do not alter the emulator to fit an unexplained reference discrepancy.

Next: independently acquire release artifacts and verify provenance against the matching source and screenshots; compare normalized 64x32 reference pixels programmatically and record mismatch coordinates. Distinguish fixture/version problems from actual emulator errors. Keep the smoke workflow's narrow scope explicit. No browser prototype or further conformance claims until the discrepancy has been investigated.

## Reference discrepancy resolution

Rechecked CI run 46354475731, job 141635246784 (head 6d1e87baae259dcb1898bbed1cb9e4e09e593bb2). Both downloaded v4.2 PNGs are 768x384 RGBA. Sampled the center of each 12x12 guest-pixel block, then compared all 2048 binary pixels with the ASCII framebuffer in the CI job log. A separate minimal diagnostic decoder of the fetched ROM bytes also agreed with both logged frames at every pixel.

- Splash reference PNG Git blob ea0960e1d1565148c72f8cabc70e13f23161bcb7. The center samples contain 1525 pixels of RGBA (153,103,0,255), 520 of (255,204,1,255), and 3 of (153,102,1,255). Exact background-color equality misclassified the last three at zero-based coordinates (41,21), (42,21), (43,22). Classifying red > 200 as set and red <= 200 as clear resolves all differences.
- IBM reference PNG Git blob db3b0c959f7c3982bd1fc7252d4b7c0e242c5f2a. All 2048 pixels match; the same threshold separates the two reference colors.
- Reconstructed the canonical P1 PBM from each matched logged frame and independently computed SHA-256 (SHA-256 implementation checked against the standard abc vector). Both hashes match those reported by CI above.

No interpreter rendering changes are justified by these results. The workflow now asserts each reference-verified PBM hash and the expected final PC (024e for splash, 0228 for IBM, established by the minimal decoder). The runner reports the actual final PC. This is a regression gate for these particular fixtures and serialization, not an assertion of complete CHIP-8 conformance. The new head still requires CI evidence; historical behavior and the Corax+/flags/quirks tests remain open.
