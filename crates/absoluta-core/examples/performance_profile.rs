//! Reproducible, in-process phase baseline. Synthetic data only, no I/O.
//! Separate compiler phases from execution of an already checked program.
use absoluta_core::{
    CheckedProgram, FileId, RuntimeHost, RuntimeLimits, ScalarType, SourceFile,
    ai::{
        CLASSIFY, ClassifyOptions,
        profile::Profile,
        protocol::prepare,
        runtime::{Authorization, FixtureProvider, FixtureStep, Limits, Request, Session},
    },
    analyze_effects, check_program, lex, lower_program, parse_program, resolve_program,
    run_program,
    table::{Cell, ColumnSpec, Schema, Separator, Table, read_csv},
};
use std::{hint::black_box, time::Instant};

const SAMPLES: usize = 31;
const WARMUP: usize = 3;

fn measure(name: &str, size: usize, mut operation: impl FnMut() -> u128) {
    for _ in 0..WARMUP {
        operation();
    }
    let mut samples: Vec<_> = (0..SAMPLES).map(|_| operation()).collect();
    samples.sort_unstable();
    println!(
        "F5_PROFILE workload={name} size={size} samples={SAMPLES} median_ns={} p95_ns={} min_ns={} max_ns={}",
        samples[SAMPLES / 2],
        samples[(SAMPLES * 95).div_ceil(100) - 1],
        samples[0],
        samples[SAMPLES - 1],
    );
}

fn checked(source: &SourceFile) -> CheckedProgram {
    check_program(resolve_program(lower_program(parse_program(source).unwrap())).unwrap()).unwrap()
}

#[derive(Default)]
struct Console(String);

impl RuntimeHost for Console {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn language(size: usize) {
    let numbers = (1..=size)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let text = format!(
        "fn double(int number) -> int:\n    return number * 2\nnumbers = [{numbers}]\ntotal = 0\nfor number in numbers:\n    total = total + double(number)\nshow total\n"
    );
    let source =
        SourceFile::from_bytes(FileId::new(1), "profile.abs".into(), text.into_bytes()).unwrap();
    let program = checked(&source);
    let expected = format!("{}\n", size * (size + 1));
    let expected_tokens = lex(&source).unwrap().len();

    measure("lex", size, || {
        let start = Instant::now();
        let tokens = black_box(lex(&source).unwrap());
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(tokens.len(), expected_tokens);
        elapsed
    });
    measure("parse_including_lex", size, || {
        let start = Instant::now();
        let syntax = black_box(parse_program(&source).unwrap());
        let elapsed = start.elapsed().as_nanos();
        black_box(syntax);
        elapsed
    });
    measure("lower", size, || {
        let syntax = parse_program(&source).unwrap();
        let start = Instant::now();
        let lowered = black_box(lower_program(syntax));
        let elapsed = start.elapsed().as_nanos();
        black_box(lowered);
        elapsed
    });
    measure("resolve", size, || {
        let lowered = lower_program(parse_program(&source).unwrap());
        let start = Instant::now();
        let resolved = black_box(resolve_program(lowered).unwrap());
        let elapsed = start.elapsed().as_nanos();
        black_box(resolved);
        elapsed
    });
    measure("check", size, || {
        let resolved = resolve_program(lower_program(parse_program(&source).unwrap())).unwrap();
        let start = Instant::now();
        let checked = black_box(check_program(resolved).unwrap());
        let elapsed = start.elapsed().as_nanos();
        black_box(checked);
        elapsed
    });
    measure("effects", size, || {
        let start = Instant::now();
        let effects = black_box(analyze_effects(&program).unwrap());
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(effects.len(), 1);
        elapsed
    });
    measure("checked_execute", size, || {
        let mut host = Console::default();
        let start = Instant::now();
        run_program(&program, &mut host, RuntimeLimits::default()).unwrap();
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(host.0, expected);
        elapsed
    });
    measure("compile_execute", size, || {
        let mut host = Console::default();
        let start = Instant::now();
        let program = checked(&source);
        run_program(&program, &mut host, RuntimeLimits::default()).unwrap();
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(host.0, expected);
        elapsed
    });
}

fn ai_table(size: usize) -> Table {
    let schema = Schema::new(vec![
        ColumnSpec {
            name: "id".into(),
            kind: ScalarType::Text,
        },
        ColumnSpec {
            name: "message".into(),
            kind: ScalarType::Text,
        },
    ])
    .unwrap();
    let mut csv = String::from("id,message\n");
    for i in 0..size {
        use std::fmt::Write as _;
        writeln!(csv, "{i:04},Synthetic invoice").unwrap();
    }
    read_csv(csv.as_bytes(), schema, Separator::default()).unwrap()
}

fn ai_fixture(size: usize) {
    let input = ai_table(size);
    let options = ClassifyOptions {
        column: "message".into(),
        categories: vec!["Billing".into(), "Other".into()],
        output: "category".into(),
        fallback: None,
    };
    let reply = br#"{"category":"Billing"}"#;
    measure("ai_fixture_classify", size, || {
        let provider = FixtureProvider::new(
            (0..size)
                .map(|_| FixtureStep::Reply(reply.to_vec()))
                .collect(),
        )
        .unwrap();
        let mut session =
            Session::new(provider, Authorization::FixtureOnly, Limits::default()).unwrap();
        let start = Instant::now();
        let output = session.classify(&input, &options).unwrap();
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(output.len(), size);
        assert_eq!(session.usage().calls, size);
        assert_eq!(session.provider().remaining(), 0);
        for i in 0..size {
            assert_eq!(output.cell(i, 0), input.cell(i, 0));
            assert_eq!(output.cell(i, 1), input.cell(i, 1));
            assert_eq!(output.cell(i, 2), Some(Cell::Text("Billing")));
            assert_eq!(output.cell(i, 3), Some(Cell::Text("valid")));
            assert_eq!(output.cell(i, 4), Some(Cell::Text("none")));
        }
        elapsed
    });
}

fn codecs() {
    let categories = vec!["Billing".into(), "Other".into()];
    let input = "Synthetic invoice with accents é and \"quotes\".";
    for profile in Profile::ALL {
        let name = format!("codec_{}_prepare", profile.name());
        let make = || {
            prepare(
                profile,
                profile.default_model(),
                Request {
                    intent: CLASSIFY.id,
                    text: input,
                    categories: &categories,
                    response_limit: 128,
                },
            )
            .unwrap()
        };
        let expected = make();
        measure(&name, input.len(), || {
            let start = Instant::now();
            let output = black_box(make());
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(output.body(), expected.body());
            assert_eq!(output.path(), expected.path());
            assert_eq!(output.model(), expected.model());
            elapsed
        });
    }
}

fn main() {
    for size in [100, 1000] {
        language(size);
    }
    for size in [10, 100] {
        ai_fixture(size);
    }
    codecs();
}
