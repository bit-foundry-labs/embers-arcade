# Research charter
Hypothesis: temporal isolation and coordinated scheduling can reduce interactive timing variability under competing AI workloads. No performance advantage is assumed.

## Method
Use identical interpreter code, test programs, instruction budgets and input traces across platforms. Establish correctness before performance measurement. Compare Linux default scheduling and SCHED_DEADLINE where supported against future Embers scheduling. Record hardware, OS revisions, build flags, workload configuration and repeated trials. Report median, p95/p99, maximum frame lateness, deadline miss ratio and CPU usage. Report energy only with suitable physical measurement. Separate guest virtual timing from host scheduling latency. QEMU is suitable for functional integration, not native latency claims. Use synthetic CPU contention first, then actual inference as a distinct experiment. Include idle controls and warm-up.

## Integration gates
Embers user-mode execution, monotonic clocks/timers, scheduling and IPC interfaces must be available and validated before native integration. GPU/NPU experiments are deferred pending drivers and DMA isolation. No kernel-specific code in the portable interpreter. Upstream any general kernel mechanism through normal review.

## Starting references (literature review pending)
- Liu and Layland (1973), Scheduling Algorithms for Multiprogramming in a Hard-Real-Time Environment, DOI 10.1145/321738.321743.
- Abeni and Buttazzo (1998), Integrating Multimedia Applications in Hard Real-Time Systems.
- Linux SCHED_DEADLINE documentation: https://docs.kernel.org/scheduler/sched-deadline.html
- CHIP-8 conformance suite: https://github.com/Timendus/chip8-test-suite (review license and compatibility before importing).
