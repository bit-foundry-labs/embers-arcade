//! Bounded, deterministic host runner. No wall-clock timing or device access.

use embers_arcade::{Fault, Machine, StepOutcome, DISPLAY_HEIGHT, DISPLAY_WIDTH};
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::ExitCode;

const MAX_ROM_BYTES: u64 = 3584;
const MAX_TICKS: u32 = 60_000;
const MAX_STEPS_PER_TICK: u32 = 10_000;
const MAX_ATTEMPTS: u64 = 10_000_000;

#[derive(Debug, PartialEq, Eq)]
struct Report {
    ticks: u32,
    attempts: u64,
    retired: u64,
    random_bytes: u64,
    waiting_for_key: bool,
}

fn next_random(state: &mut u32) -> u8 {
    // Fully specified wrapping LCG; not cryptographic or historical VIP randomness.
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 24) as u8
}

fn run(machine: &mut Machine, ticks: u32, steps_per_tick: u32, seed: u32) -> Result<Report, Fault> {
    let mut state = seed;
    let mut report = Report {
        ticks: 0,
        attempts: 0,
        retired: 0,
        random_bytes: 0,
        waiting_for_key: false,
    };
    for _ in 0..ticks {
        machine.tick();
        report.ticks += 1;
        for _ in 0..steps_per_tick {
            report.attempts += 1;
            let mut outcome = machine.step()?;
            if outcome == StepOutcome::BlockedOnRandom {
                report.random_bytes += 1;
                outcome = machine.step_with_random(next_random(&mut state))?;
            }
            match outcome {
                StepOutcome::Retired => report.retired += 1,
                StepOutcome::BlockedOnVblank => break,
                StepOutcome::BlockedOnKey => {
                    report.waiting_for_key = true;
                    return Ok(report);
                }
                StepOutcome::BlockedOnRandom => unreachable!("random byte was supplied"),
            }
        }
    }
    Ok(report)
}

fn write_pbm(out: &mut impl Write, machine: &Machine) -> io::Result<()> {
    writeln!(out, "P1")?;
    writeln!(out, "{DISPLAY_WIDTH} {DISPLAY_HEIGHT}")?;
    for row in machine.framebuffer() {
        for x in 0..DISPLAY_WIDTH {
            if x != 0 {
                write!(out, " ")?;
            }
            write!(out, "{}", (row >> x) & 1)?;
        }
        writeln!(out)?;
    }
    Ok(())
}

fn execute() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = args
        .next()
        .ok_or("usage: trace ROM TICKS STEPS_PER_TICK [SEED [BOOT_BYTE]]")?;
    let mut parse = |name: &str| -> Result<u32, String> {
        args.next()
            .and_then(|s| s.into_string().ok())
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("missing or invalid {name}"))
    };
    let ticks = parse("TICKS")?;
    let steps = parse("STEPS_PER_TICK")?;
    let seed = match args.next() {
        Some(value) => value
            .into_string()
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or("invalid SEED")?,
        None => 1,
    };
    let boot_byte = match args.next() {
        Some(value) => Some(
            value
                .into_string()
                .ok()
                .and_then(|s| s.parse::<u8>().ok())
                .ok_or("invalid BOOT_BYTE")?,
        ),
        None => None,
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    if ticks == 0
        || ticks > MAX_TICKS
        || steps == 0
        || steps > MAX_STEPS_PER_TICK
        || u64::from(ticks) * u64::from(steps) > MAX_ATTEMPTS
    {
        return Err("execution budget outside supported bounds".into());
    }

    let mut rom = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_ROM_BYTES + 1)
        .read_to_end(&mut rom)
        .map_err(|e| e.to_string())?;
    if rom.is_empty() || rom.len() as u64 > MAX_ROM_BYTES {
        return Err("ROM must contain 1..=3584 bytes".into());
    }
    let mut machine = Machine::new();
    match boot_byte {
        Some(value) => machine.load_with_boot_byte(&rom, value),
        None => machine.load(&rom),
    }
    .map_err(|e| format!("{e:?}"))?;
    if let Some(value) = boot_byte {
        eprintln!("boot_byte={value}");
    }
    let report =
        run(&mut machine, ticks, steps, seed).map_err(|e| format!("guest fault: {e:?}"))?;
    eprintln!(
        "seed={seed} ticks={} attempts={} retired={} random_bytes={} waiting_for_key={}",
        report.ticks, report.attempts, report.retired, report.random_bytes, report.waiting_for_key
    );
    eprintln!("final_pc={:04x}", machine.pc);
    write_pbm(&mut io::stdout().lock(), &machine).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("trace: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infinite_loop_is_bounded() {
        let mut m = Machine::new();
        m.load(&[0x12, 0x00]).unwrap();
        let r = run(&mut m, 3, 7, 1).unwrap();
        assert_eq!((r.ticks, r.attempts, r.retired), (3, 21, 21));
    }

    #[test]
    fn key_wait_terminates_without_busy_loop() {
        let mut m = Machine::new();
        m.load(&[0xf0, 0x0a]).unwrap();
        let r = run(&mut m, 20, 20, 1).unwrap();
        assert!(r.waiting_for_key);
        assert_eq!((r.ticks, r.attempts, r.retired), (1, 1, 0));
    }

    #[test]
    fn random_stream_is_reproducible() {
        let mut a = Machine::new();
        let mut b = Machine::new();
        let program = [0xc0, 0xff, 0x12, 0x00];
        a.load(&program).unwrap();
        b.load(&program).unwrap();
        let first = run(&mut a, 5, 5, 42).unwrap();
        let second = run(&mut b, 5, 5, 42).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.random_bytes, 13);
        assert_eq!(a.v, b.v);
        assert_eq!(a.pc, b.pc);
    }

    #[test]
    fn font_draw_exports_exact_pixels() {
        let mut m = Machine::new();
        m.load(&[0x60, 0, 0xf0, 0x29, 0xd0, 0x05, 0x12, 0x06])
            .unwrap();
        run(&mut m, 1, 4, 1).unwrap();
        let mut pbm = Vec::new();
        write_pbm(&mut pbm, &m).unwrap();
        let image = String::from_utf8(pbm).unwrap();
        let mut words = image.split_whitespace();
        assert_eq!(words.next(), Some("P1"));
        assert_eq!(words.next(), Some("64"));
        assert_eq!(words.next(), Some("32"));
        let pixels: Vec<_> = words.collect();
        assert_eq!(pixels.len(), 64 * 32);
        assert_eq!(&pixels[..5], &["1", "1", "1", "1", "0"]);
        assert_eq!(&pixels[64..69], &["1", "0", "0", "1", "0"]);
    }
}
