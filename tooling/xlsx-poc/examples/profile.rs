//! Bounded profile of synthetic fixtures, not a comparison with other readers.
//! No filesystem or network I/O other than reporting to stdout.
use absoluta_xlsx_poc::{Column, Scalar, ScalarType, inspect, read_table};
use std::time::{Duration, Instant};

fn main() {
    let columns = [
        Column {
            name: "id".to_owned(),
            kind: ScalarType::Text,
        },
        Column {
            name: "nome".to_owned(),
            kind: ScalarType::Text,
        },
        Column {
            name: "idade".to_owned(),
            kind: ScalarType::Int,
        },
        Column {
            name: "ativo".to_owned(),
            kind: ScalarType::Bool,
        },
    ];
    for (rows, bytes) in [
        (
            100_usize,
            include_bytes!("../tests/fixtures/physical/writer_100.xlsx").as_slice(),
        ),
        (
            1000,
            include_bytes!("../tests/fixtures/physical/writer_1000.xlsx").as_slice(),
        ),
        (
            10_000,
            include_bytes!("../tests/fixtures/physical/writer_10000.xlsx").as_slice(),
        ),
    ] {
        let stats = inspect(bytes).expect("inspect synthetic profile");
        let mut samples = [Duration::ZERO; 7];
        for sample in &mut samples {
            let start = Instant::now();
            let table = read_table(bytes, "Clientes", &columns).expect("decode synthetic profile");
            *sample = start.elapsed();
            assert_eq!(table.len(), rows);
            // Full typed validation occurs outside the measured interval.
            for idx in 0..rows {
                let i = idx + 1;
                assert_eq!(table.sheet_row(idx), Some(i + 1));
                assert_eq!(table.cell(idx, 0), Some(&Scalar::Text(format!("{i:05}"))));
                assert_eq!(
                    table.cell(idx, 1),
                    Some(&Scalar::Text("João & Ana".to_owned()))
                );
                assert_eq!(table.cell(idx, 2), Some(&Scalar::Int(20 + (i % 70) as i64)));
                assert_eq!(
                    table.cell(idx, 3),
                    Some(&Scalar::Bool(!i.is_multiple_of(2)))
                );
            }
        }
        samples.sort_unstable();
        println!(
            "rows={rows} input={} expanded={} guard_events={} median_ms={:.3} samples=7",
            bytes.len(),
            stats.expanded_bytes,
            stats.xml_events,
            samples[3].as_secs_f64() * 1000.0
        );
    }
}
