//! E4.4b bounded synthetic resource fixtures. Await a fixed gate before
//! allocation or CPU work. This is not a production worker or security sandbox.

use std::{
    hint::black_box,
    io::{self, Read, Write},
    process::ExitCode,
    time::{Duration, Instant},
};

const SMALL: usize = 8 * 1024 * 1024;
const LARGE: usize = 128 * 1024 * 1024;

fn gate() -> bool {
    let mut input = Vec::new();
    io::stdin().lock().take(4).read_to_end(&mut input).is_ok() && input == b"run"
}

fn memory(size: usize) -> &'static [u8] {
    let mut bytes = Vec::<u8>::new();
    if bytes.try_reserve_exact(size).is_err() {
        return b"denied";
    }
    // Commit/touch the finite allocation; do not just reserve capacity.
    bytes.resize(size, 1);
    black_box(&bytes);
    b"allocated"
}

fn cpu() -> &'static [u8] {
    // Finite fallback for the no-limit control and an unenforced limit.
    let until = Instant::now() + Duration::from_secs(5);
    let mut value = 1_u64;
    while Instant::now() < until {
        for _ in 0..4096 {
            value = black_box(value.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
        }
    }
    black_box(value);
    b"complete"
}

fn main() -> ExitCode {
    let mut args = std::env::args();
    let mode = args.nth(1);
    if args.next().is_some() || !gate() {
        return ExitCode::from(2);
    }
    let result = match mode.as_deref() {
        Some("small") => memory(SMALL),
        Some("large") => memory(LARGE),
        Some("cpu") => cpu(),
        // E4.4c: gated, finite uncooperative fixture for occupied slots.
        Some("hold") => {
            let mut stdout = io::stdout().lock();
            if stdout
                .write_all(b"started")
                .and_then(|()| stdout.flush())
                .is_err()
            {
                return ExitCode::from(3);
            }
            std::thread::sleep(Duration::from_secs(30));
            return ExitCode::from(4);
        }
        _ => return ExitCode::from(2),
    };
    let mut stdout = io::stdout().lock();
    if stdout
        .write_all(result)
        .and_then(|()| stdout.flush())
        .is_err()
    {
        return ExitCode::from(3);
    }
    ExitCode::SUCCESS
}
