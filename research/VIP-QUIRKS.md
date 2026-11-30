# EA-001: CHIP-8 profile quirks validation

## Baseline and provenance
PR #4 merged at 96d5cd7b355175e9edd7aaaec3e3788d399320f1. The 44 internal tests and four external graphics/arithmetic fixtures had passed. This phase adds an optional boot parameter, two unit tests and a diagnostic workflow; it does not modify instruction semantics.

External test: Timendus v4.2, bin/5-quirks.ch8 (3232 bytes), Git blob 1c87f6cde015ad494756a8252f027de0f23e1ffa, SHA-256 d839350268a3e73c7a16562b3d23c85aa1b92a567f5f61bd6727b1ea44635679. The GPLv3 ROM is fetched as a guest input, not committed, redistributed or linked. Source: https://github.com/Timendus/chip8-test-suite/blob/v4.2/src/tests/5-quirks.8o. Reference: pictures/quirks.png, Git blob 0cd0df7cebf9c1cdfa66a78f5695883e29bce2e3.

## Expected CHIP-8 results
| Quirk | Expected |
| --- | --- |
| VF reset | ON |
| Memory index increment | ON |
| Display wait | ON |
| Clipping | ON |
| VX-only shifting | OFF |
| VX-based offset jump | OFF |

All six checkmarks should appear. The upstream README describes SLOW as an inconclusive display-wait test at insufficient cycles per frame. Inspect the actual results rather than changing semantics based on a diagnostic mismatch.

## Protocol
The upstream ROM documents selection value 1 at guest address 0x1FF. The new load_with_boot_byte API initializes this byte only after successful normal load; ordinary loads still reset it to zero. The trace CLI accepts it as the optional positional argument after seed. No generic memory-write interface or ROM-specific dispatch is introduced.

Run twice at 1200 virtual ticks and 100 step slots per tick, and again at 2400 ticks; use seed 42 and boot byte 1 throughout. These are experimental bounds, not physical CPU rates. Compare frames and reports across runs. The source ends its results screen in a key wait; verify the reported PC corresponds to the final Fx0A, and compare the complete 64x32 guest framebuffer against the upstream passing reference, accounting for screenshot color normalization. A blocked key alone is not proof of completion. If any marker disagrees, isolate the relevant execution path and distinguish scheduler/adapter behavior from core semantics.

Status: all six reference markers match; strict regression gates added, awaiting final-head CI. No support for SUPER-CHIP, XO-CHIP, exact historical hardware timing, or complete keypad/audio validation is claimed.

## Independent reference evidence
Diagnostic head 689b87b2f3f1faac501612e8d226b3cb4c9eb7a2; run 46424223884, job 141866911511. ROM checksum, repeated frame/report comparisons and longer-budget comparison passed. Seed 42, boot byte 1, 100 slots/tick: 269 ticks, 2760 attempted slots, 2491 retired instructions, no random bytes, waiting_for_key=true, final PC 0766. The pinned ROM bytes at that PC encode F00A, followed by a call and jump, consistent with the final results-screen wait in upstream source.

Independently decoded the pinned 768x384 RGBA reference PNG. Sampled the center of each 12x12 guest-pixel block. The sampled palette contains 1556 background pixels (153,102,1,255) and 492 foreground pixels (255,204,1,255). Classifying red > 200 as set and comparing with all 32 CI ASCII framebuffer rows yields 0 mismatches out of 2048. All six expected markers match. Canonical PBM SHA-256 from the CI run: afcabad4657d1817181dec6f3d59063b2790c77e4c097bc4da8e77569ba811f7.

Added strict framebuffer hash and final PC assertions. No opcode semantic changes were required. Existing graphics and opcode external workflows passed on the diagnostic head; Rust formatting failed on one assertion (run 46424223822), preventing Clippy and internal tests. Exact rustfmt fix applied. All final-head gates still require verification. This demonstrates the six selected quirks under the specified virtual scheduling budget, not cycle-accurate hardware fidelity or full keypad/audio conformance.
