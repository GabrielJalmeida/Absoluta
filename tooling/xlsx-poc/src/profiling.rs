//! Test-only timings. No persistent state, I/O, or timing in the published codec.
use crate::{Column, DecodedTable, Scalar, ScalarType, WorkbookPreview};
use std::cell::RefCell;
use std::time::Instant;

#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum Phase {
    Schema,
    Envelope,
    ZipIndex,
    Physical,
    XmlGuard,
    Graph,
    Resources,
    Worksheets,
}

const PHASES: [(&str, Phase); 8] = [
    ("schema", Phase::Schema),
    ("envelope", Phase::Envelope),
    ("zip_index", Phase::ZipIndex),
    ("physical", Phase::Physical),
    ("xml_guard", Phase::XmlGuard),
    ("graph", Phase::Graph),
    ("resources", Phase::Resources),
    ("worksheets", Phase::Worksheets),
];

#[derive(Default)]
struct Trace {
    nanos: [u128; PHASES.len()],
    calls: [usize; PHASES.len()],
}

thread_local! {
    static ACTIVE: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

// Neither a lock nor a RefCell borrow is held while evaluating the expression.
pub(crate) fn measure<T>(phase: Phase, action: impl FnOnce() -> T) -> T {
    if !ACTIVE.with(|slot| slot.borrow().is_some()) {
        return action();
    }
    let start = Instant::now();
    let result = action();
    let elapsed = start.elapsed().as_nanos();
    ACTIVE.with(|slot| {
        if let Some(trace) = slot.borrow_mut().as_mut() {
            trace.nanos[phase as usize] += elapsed;
            trace.calls[phase as usize] += 1;
        }
    });
    result
}

struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        ACTIVE.with(|slot| {
            slot.borrow_mut().take();
        });
    }
}

fn capture<T>(action: impl FnOnce() -> T) -> (T, Trace, u128) {
    ACTIVE.with(|slot| {
        assert!(slot.borrow().is_none());
        *slot.borrow_mut() = Some(Trace::default());
    });
    let _reset = Reset;
    let start = Instant::now();
    let value = action();
    let total = start.elapsed().as_nanos();
    let trace = ACTIVE.with(|slot| slot.borrow_mut().take().expect("active trace"));
    (value, trace, total)
}

fn columns() -> Vec<Column> {
    [
        ("id", ScalarType::Text),
        ("nome", ScalarType::Text),
        ("idade", ScalarType::Int),
        ("ativo", ScalarType::Bool),
    ]
    .into_iter()
    .map(|(name, kind)| Column {
        name: name.into(),
        kind,
    })
    .collect()
}

const FIXTURES: [(usize, &[u8]); 3] = [
    (
        100,
        include_bytes!("../tests/fixtures/physical/writer_100.xlsx"),
    ),
    (
        1000,
        include_bytes!("../tests/fixtures/physical/writer_1000.xlsx"),
    ),
    (
        10000,
        include_bytes!("../tests/fixtures/physical/writer_10000.xlsx"),
    ),
];

fn check_table(table: &DecodedTable, rows: usize, schema: &[Column]) {
    assert_eq!(table.columns(), schema);
    assert_eq!(table.len(), rows);
    for index in 0..rows {
        let i = index + 1;
        assert_eq!(table.cell(index, 0), Some(&Scalar::Text(format!("{i:05}"))));
        assert_eq!(
            table.cell(index, 1),
            Some(&Scalar::Text("João & Ana".into()))
        );
        assert_eq!(
            table.cell(index, 2),
            Some(&Scalar::Int(20 + (i % 70) as i64))
        );
        assert_eq!(
            table.cell(index, 3),
            Some(&Scalar::Bool(!i.is_multiple_of(2)))
        );
        assert_eq!(table.sheet_row(index), Some(i + 1));
    }
}

fn check_preview(preview: &WorkbookPreview, rows: usize) {
    assert_eq!(preview.sheets, ["Clientes", "Outra"]);
    assert_eq!(preview.selected_sheet.as_deref(), Some("Clientes"));
    let table = preview.table.as_ref().expect("selected worksheet");
    assert_eq!(table.total_rows, rows);
    assert_eq!(table.rows.len(), rows.min(10));
    let names: Vec<_> = table
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(names, ["id", "nome", "idade", "ativo"]);
    for (index, cells) in table.rows.iter().enumerate() {
        let i = index + 1;
        assert_eq!(cells.len(), 4);
        let expected = [
            (crate::PreviewKind::Text, format!("{i:05}")),
            (crate::PreviewKind::Text, "João & Ana".into()),
            (crate::PreviewKind::Number, (20 + i % 70).to_string()),
            (crate::PreviewKind::Bool, (!i.is_multiple_of(2)).to_string()),
        ];
        for (cell, (kind, text)) in cells.iter().zip(expected) {
            assert_eq!(
                (cell.kind, cell.text.as_str(), cell.truncated),
                (kind, text.as_str(), false)
            );
        }
    }
}

fn median(mut values: Vec<u128>) -> u128 {
    assert!(!values.is_empty());
    values.sort_unstable();
    values[values.len() / 2]
}

fn report(rows: usize, operation: &str, samples: &[(Trace, u128)]) {
    let totals: Vec<_> = samples.iter().map(|(_, total)| *total).collect();
    print!(
        "XLSX_PROFILE operation={operation} rows={rows} samples={} total_ns={} min_ns={} max_ns={}",
        samples.len(),
        median(totals.clone()),
        totals.iter().min().unwrap(),
        totals.iter().max().unwrap()
    );
    for (name, phase) in PHASES {
        let index = phase as usize;
        let calls = samples[0].0.calls[index];
        assert!(samples.iter().all(|(trace, _)| trace.calls[index] == calls));
        let nanos = median(
            samples
                .iter()
                .map(|(trace, _)| trace.nanos[index])
                .collect(),
        );
        print!(" {name}_ns={nanos} {name}_calls={calls}");
    }
    let residual = median(
        samples
            .iter()
            .map(|(trace, total)| total.saturating_sub(trace.nanos.iter().sum::<u128>()))
            .collect(),
    );
    println!(" residual_ns={residual}");
}

#[test]
fn trace_records_valid_decode_without_changing_result() {
    let (rows, bytes) = FIXTURES[0];
    let schema = columns();
    let baseline = crate::read_table(bytes, "Clientes", &schema).unwrap();
    let (observed, trace, _) = capture(|| crate::read_table(bytes, "Clientes", &schema));
    let observed = observed.unwrap();
    assert_eq!(baseline, observed);
    check_table(&observed, rows, &schema);
    assert_eq!(trace.calls[Phase::Envelope as usize], 1);
    assert_eq!(trace.calls[Phase::Worksheets as usize], 2);
    assert!(trace.calls[Phase::Physical as usize] > 0);
    assert_eq!(
        trace.calls[Phase::Physical as usize],
        trace.calls[Phase::XmlGuard as usize]
    );
    assert!(ACTIVE.with(|slot| slot.borrow().is_none()));
}

#[test]
fn trace_preserves_rejection_and_resets_after_failure() {
    let bytes = include_bytes!("../tests/fixtures/physical/suffix.xlsx");
    let schema = columns();
    let original = crate::read_table(bytes, "Clientes", &schema).unwrap_err();
    let (observed, _, _) = capture(|| crate::read_table(bytes, "Clientes", &schema));
    assert_eq!(observed.unwrap_err(), original);
    assert!(ACTIVE.with(|slot| slot.borrow().is_none()));
}

#[test]
#[ignore = "manual performance profiling; run explicitly in release"]
fn profile_xlsx_phases() {
    let schema = columns();
    for (rows, bytes) in FIXTURES {
        check_table(
            &crate::read_table(bytes, "Clientes", &schema).unwrap(),
            rows,
            &schema,
        );
        check_preview(
            &crate::inspect_workbook(bytes, Some("Clientes")).unwrap(),
            rows,
        );
        let mut typed = Vec::new();
        let mut inspect = Vec::new();
        let mut reservation = Vec::new();
        for _ in 0..7 {
            let start = Instant::now();
            let expanded = crate::declared_expansion(bytes).unwrap();
            reservation.push(start.elapsed().as_nanos());
            assert!(expanded <= crate::MAX_EXPANDED);
            let (value, trace, elapsed) = capture(|| crate::read_table(bytes, "Clientes", &schema));
            check_table(&value.unwrap(), rows, &schema);
            typed.push((trace, elapsed));
            let (value, trace, elapsed) =
                capture(|| crate::inspect_workbook(bytes, Some("Clientes")));
            check_preview(&value.unwrap(), rows);
            inspect.push((trace, elapsed));
        }
        report(rows, "typed", &typed);
        report(rows, "inspect", &inspect);
        println!(
            "XLSX_RESERVATION rows={rows} samples=7 median_ns={}",
            median(reservation)
        );
    }
}
