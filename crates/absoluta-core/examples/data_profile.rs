//! Pure in-process workload; no ambient file effects and no changes to the runtime.
use absoluta_core::{
    ScalarType,
    table::{Cell, ColumnSpec, Schema, Separator, Table, read_xlsx, save_csv},
};
use std::fmt::Write as _;
use std::time::Instant;

const FIXTURES: [(usize, &[u8]); 3] = [
    (
        100,
        include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_100.xlsx"),
    ),
    (
        1000,
        include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_1000.xlsx"),
    ),
    (
        10000,
        include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_10000.xlsx"),
    ),
];

fn schema() -> Schema {
    Schema::new(
        [
            ("id", ScalarType::Text),
            ("nome", ScalarType::Text),
            ("idade", ScalarType::Int),
            ("ativo", ScalarType::Bool),
        ]
        .into_iter()
        .map(|(name, kind)| ColumnSpec {
            name: name.into(),
            kind,
        })
        .collect(),
    )
    .unwrap()
}

fn expected_csv(rows: usize) -> String {
    let mut result = String::from("id,nome,idade,ativo\n");
    for i in (1..=rows).step_by(2) {
        writeln!(&mut result, "{i:05},João & Ana,{},true", 20 + i % 70).unwrap();
    }
    result
}

fn check_table(table: &Table, rows: usize, stride: usize) {
    assert_eq!(table.len(), rows);
    for row in 0..rows {
        let i = row * stride + 1;
        assert_eq!(table.cell(row, 0), Some(Cell::Text(&format!("{i:05}"))));
        assert_eq!(table.cell(row, 1), Some(Cell::Text("João & Ana")));
        assert_eq!(table.cell(row, 2), Some(Cell::Int(20 + (i % 70) as i64)));
        assert_eq!(table.cell(row, 3), Some(Cell::Bool(!i.is_multiple_of(2))));
        assert_eq!(table.worksheet_row(row), Some(i + 1));
    }
}

fn run(rows: usize, bytes: &[u8], expected: &str) -> [u128; 4] {
    let schema = schema();
    let start = Instant::now();
    let table = read_xlsx(bytes, "Clientes", schema).unwrap();
    let read = start.elapsed().as_nanos();
    let filter_start = Instant::now();
    let filtered = table.filter_eq("ativo", Cell::Bool(true)).unwrap();
    let filter = filter_start.elapsed().as_nanos();
    let save_start = Instant::now();
    let csv = save_csv(&filtered, Separator::default()).unwrap();
    let save = save_start.elapsed().as_nanos();
    let total = start.elapsed().as_nanos();
    // Oracles run after timing.
    check_table(&table, rows, 1);
    check_table(&filtered, rows / 2, 2);
    assert_eq!(csv, expected.as_bytes());
    [read, filter, save, total]
}

fn main() {
    for (rows, bytes) in FIXTURES {
        let expected = expected_csv(rows);
        run(rows, bytes, &expected);
        let samples: Vec<_> = (0..7).map(|_| run(rows, bytes, &expected)).collect();
        let med = |index: usize| {
            let mut values: Vec<_> = samples.iter().map(|sample| sample[index]).collect();
            values.sort_unstable();
            values[3]
        };
        let total_min = samples.iter().map(|s| s[3]).min().unwrap();
        let total_max = samples.iter().map(|s| s[3]).max().unwrap();
        println!(
            "CORE_PROFILE rows={rows} samples=7 read_ns={} filter_ns={} save_ns={} total_ns={} min_ns={total_min} max_ns={total_max}",
            med(0),
            med(1),
            med(2),
            med(3)
        );
    }
}
