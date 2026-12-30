//! E4.4a fixed synthetic worker for direct-child lifecycle experiments.
//! No user-supplied source, entrypoint, command, host, grants or network.

use std::{
    io::{self, Read, Write},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use absoluta_core::{
    FileId, RuntimeLimits, SourceFile,
    backend_codec::{CodecLimits, decode_arguments, encode_return},
    backend_control::{CancellationToken, InvocationControl},
    backend_invoke::PureBundle,
    check_program, lower_program, parse_program, resolve_program,
};

const REQUEST_CAP: usize = 64 * 1024;
const RESPONSE_CAP: usize = 256 * 1024;
const FIXTURE: &str = "fn multiply(int a, int b) -> int:\n    a * b\nshow 99";

fn invoke() -> Result<(), ()> {
    // Read at most cap + one sentinel, even if the parent is misconfigured.
    let mut body = Vec::new();
    io::stdin()
        .lock()
        .take((REQUEST_CAP + 1) as u64)
        .read_to_end(&mut body)
        .map_err(|_| ())?;
    if body.len() > REQUEST_CAP {
        return Err(());
    }
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "synthetic.abs".into(),
        FIXTURE.as_bytes().to_vec(),
    )
    .map_err(|_| ())?;
    let program = check_program(
        resolve_program(lower_program(parse_program(&source).map_err(|_| ())?)).map_err(|_| ())?,
    )
    .map_err(|_| ())?;
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).map_err(|_| ())?;
    let entry = bundle.entrypoint(function).map_err(|_| ())?;
    let limits = RuntimeLimits::default();
    let codec = CodecLimits::default();
    let token = CancellationToken::new();
    // Internal guard only; the parent's earlier independent deadline
    // governs process lifetime. Never serialize a monotonic Instant.
    let guard = Instant::now() + Duration::from_secs(30);
    let control = InvocationControl::new(token.clone(), guard);
    let arguments =
        decode_arguments(entry.contract(), &body, codec, limits, &control).map_err(|_| ())?;
    let result = bundle
        .invoke_controlled(
            &entry,
            arguments,
            limits,
            InvocationControl::new(token, guard),
        )
        .map_err(|_| ())?;
    let bytes =
        encode_return(entry.contract(), &result, codec, limits, &control).map_err(|_| ())?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(&bytes).map_err(|_| ())?;
    stdout.flush().map_err(|_| ())
}

fn marker(bytes: &[u8]) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(bytes)?;
    stdout.flush()
}

fn overrun() -> io::Result<()> {
    // Finite deliberate protocol violation, not arbitrary output generation.
    let mut stdout = io::stdout().lock();
    let chunk = [b'x'; 4096];
    for _ in 0..RESPONSE_CAP / chunk.len() {
        stdout.write_all(&chunk)?;
    }
    stdout.write_all(b"x")?;
    stdout.flush()
}

fn main() -> ExitCode {
    let mut args = std::env::args();
    let mode = args.nth(1);
    if args.next().is_some() {
        return ExitCode::from(2);
    }
    match mode.as_deref() {
        Some("invoke") => match invoke() {
            Ok(()) => ExitCode::SUCCESS,
            Err(()) => ExitCode::from(3),
        },
        // Deliberately uncooperative, finite fallback. Never reads stdin.
        Some("hang") => {
            if marker(b"started").is_ok() {
                thread::sleep(Duration::from_secs(30));
            }
            ExitCode::from(4)
        }
        Some("fail") => {
            let _ = marker(b"partial");
            ExitCode::from(5)
        }
        Some("overrun") => {
            if overrun().is_ok() {
                thread::sleep(Duration::from_secs(30));
            }
            ExitCode::from(6)
        }
        _ => ExitCode::from(2),
    }
}
