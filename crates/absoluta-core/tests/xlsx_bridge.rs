use absoluta_core::table::{
    Cell, ColumnSpec, ErrorKind, RowOrigin, Schema, Separator, XlsxDecodeErrorKind as K, XlsxError,
    XlsxGuardError as G, read_csv, read_json, read_xlsx, save_csv, save_json,
};
use absoluta_core::table_runtime::{TableLimits, TableRuntime, TableRuntimeError};
use absoluta_core::{FiniteFloat, ScalarType as T};

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../tooling/xlsx-poc/tests/fixtures/",
            $name,
            ".xlsx"
        ))
    };
}

const ONE: &[u8] = fixture!("physical/writer_1");
const CSV: &str = "id,nome,idade,ativo\n00001,João & Ana,21,true\n";
const JSON: &str = r#"[{"id":"00001","nome":"João & Ana","idade":21,"ativo":true}]"#;

fn schema(columns: &[(&str, T)]) -> Schema {
    Schema::new(
        columns
            .iter()
            .map(|&(name, kind)| ColumnSpec {
                name: name.into(),
                kind,
            })
            .collect(),
    )
    .unwrap()
}
fn clients() -> Schema {
    schema(&[
        ("id", T::Text),
        ("nome", T::Text),
        ("idade", T::Int),
        ("ativo", T::Bool),
    ])
}

#[test]
fn moves_native_types_into_canonical_table() {
    let table = read_xlsx(ONE, "Clientes", clients()).unwrap();
    assert_eq!(table.schema(), &clients());
    assert_eq!(table.len(), 1);
    assert_eq!(table.cell(0, 0), Some(Cell::Text("00001")));
    assert_eq!(table.cell(0, 1), Some(Cell::Text("João & Ana")));
    assert_eq!(table.cell(0, 2), Some(Cell::Int(21)));
    assert_eq!(table.cell(0, 3), Some(Cell::Bool(true)));
    assert_eq!(table.row_origin(0), Some(RowOrigin::Worksheet { row: 2 }));
    assert_eq!(table.origin(0), None);
    assert_eq!(table.row_origin(1), None);
}

#[test]
fn exact_sheet_without_fallback() {
    let table = read_xlsx(ONE, "Outra", schema(&[("id", T::Text)])).unwrap();
    assert_eq!(table.cell(0, 0), Some(Cell::Text("00002")));
    for sheet in ["clientes", "Ausente", ""] {
        let XlsxError::Decode(error) = read_xlsx(ONE, sheet, clients()).unwrap_err() else {
            panic!("unexpected bridge error");
        };
        assert_eq!(error.kind, K::SheetNotFound);
    }
}

#[test]
fn retains_numeric_contract() {
    let table = read_xlsx(
        fixture!("typed/numbers"),
        "Clientes",
        schema(&[("i", T::Int), ("f", T::Float)]),
    )
    .unwrap();
    assert_eq!(table.cell(0, 0), Some(Cell::Int(999999999999999)));
    assert_eq!(
        table.cell(0, 1),
        Some(Cell::Float(FiniteFloat::new(0.0).unwrap()))
    );
    assert_eq!(table.cell(1, 0), Some(Cell::Int(-25)));
    assert_eq!(
        table.cell(1, 1),
        Some(Cell::Float(FiniteFloat::new(125.0).unwrap()))
    );
}

#[test]
fn preserves_header_only_and_literal_na_null() {
    let empty = read_xlsx(fixture!("typed/header_only"), "Clientes", clients()).unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.schema(), &clients());
    assert_eq!(save_json(&empty).unwrap(), b"[]");
    let table = read_xlsx(fixture!("typed/literal_text"), "Clientes", clients()).unwrap();
    assert_eq!(table.cell(0, 0), Some(Cell::Text("0001")));
    assert_eq!(table.cell(0, 1), Some(Cell::Text("NA")));
    assert_eq!(table.cell(1, 1), Some(Cell::Text("NULL")));
}

#[test]
fn filter_keeps_original_sheet_rows_not_output_positions() {
    let table = read_xlsx(fixture!("physical/writer_100"), "Clientes", clients()).unwrap();
    let active = table.filter_eq("ativo", Cell::Bool(true)).unwrap();
    assert_eq!(table.len(), 100);
    assert_eq!(active.len(), 50);
    for i in 0..active.len() {
        assert_eq!(active.worksheet_row(i), Some(2 * i + 2));
        assert_eq!(active.cell(i, 3), Some(Cell::Bool(true)));
        assert_eq!(active.origin(i), None);
    }
}

#[test]
fn canonical_encoders_do_not_need_xlsx_specific_formatting() {
    let table = read_xlsx(ONE, "Clientes", clients()).unwrap();
    assert_eq!(
        save_csv(&table, Separator::default()).unwrap(),
        CSV.as_bytes()
    );
    assert_eq!(save_json(&table).unwrap(), JSON.as_bytes());
    for decoded in [
        read_csv(CSV.as_bytes(), clients(), Separator::default()).unwrap(),
        read_json(JSON.as_bytes(), clients()).unwrap(),
    ] {
        assert_eq!(decoded.schema(), table.schema());
        for column in 0..4 {
            assert_eq!(decoded.cell(0, column), table.cell(0, column));
        }
        assert!(matches!(decoded.row_origin(0), Some(RowOrigin::Text(_))));
        assert!(decoded.origin(0).is_some());
        assert_eq!(decoded.worksheet_row(0), None);
    }
}

#[test]
fn formula_like_text_is_not_formula_but_csv_export_keeps_protection() {
    let table = read_xlsx(
        fixture!("physical/formula_literal"),
        "Clientes",
        schema(&[("v", T::Text)]),
    )
    .unwrap();
    let filtered = table.filter_eq("v", Cell::Text("=1+2")).unwrap();
    assert_eq!(filtered.worksheet_row(0), Some(3));
    assert_eq!(save_json(&filtered).unwrap(), br#"[{"v":"=1+2"}]"#);
    let error = save_csv(&filtered, Separator::default()).unwrap_err();
    assert_eq!(error.kind, ErrorKind::FormulaRisk);
    assert_eq!(error.origin, None);
    assert_eq!(error.worksheet_row, Some(3));
    assert_eq!(error.column, Some(1));
    assert_eq!(
        error.to_string(),
        "FormulaRisk at worksheet row 3, column 1"
    );
}

#[test]
fn rejects_bad_header_and_numeric_id_with_real_coordinate() {
    for (bytes, kind) in [
        (fixture!("typed/header_wrong").as_slice(), K::Header),
        (fixture!("typed/id_number").as_slice(), K::InvalidCell),
    ] {
        let XlsxError::Decode(error) = read_xlsx(bytes, "Clientes", clients()).unwrap_err() else {
            panic!("unexpected bridge error");
        };
        assert_eq!(error.kind, kind);
        if kind == K::InvalidCell {
            assert_eq!(error.row, Some(2));
            assert_eq!(error.column, Some(1));
            assert_eq!(error.to_string(), "InvalidCell at row 2, column 1");
        }
    }
}

#[test]
fn rejects_formula_in_unselected_sheet_and_malformed_stream() {
    for (input, kind) in [
        (fixture!("formula_other_sheet").as_slice(), G::Formula),
        (fixture!("physical/suffix").as_slice(), G::InvalidZip),
    ] {
        let XlsxError::Decode(error) = read_xlsx(input, "Clientes", clients()).unwrap_err() else {
            panic!("unexpected bridge error");
        };
        assert_eq!(error.kind, K::Guard(kind));
    }
}

#[test]
fn runtime_reuses_table_operations_and_ownership() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = runtime.decode_xlsx(ONE, "Clientes", clients()).unwrap();
    let csv = runtime
        .decode(CSV.as_bytes(), clients(), Separator::default())
        .unwrap();
    let json = runtime.decode_json(JSON.as_bytes(), clients()).unwrap();
    assert_eq!(runtime.len(&table).unwrap(), 1);
    assert_eq!(runtime.show(&table).unwrap(), runtime.show(&csv).unwrap());
    assert_eq!(runtime.show(&table).unwrap(), runtime.show(&json).unwrap());
    let active = runtime.filter_eq(&table, 3, Cell::Bool(true)).unwrap();
    assert_eq!(
        runtime.encode(&active, Separator::default()).unwrap(),
        CSV.as_bytes()
    );
    assert_eq!(runtime.encode_json(&active).unwrap(), JSON.as_bytes());
    let alias = runtime.share(&table).unwrap();
    let mut foreign = TableRuntime::new(TableLimits::default());
    assert_eq!(
        foreign.len(&alias).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
}

#[test]
fn runtime_reserves_exact_logical_cost_before_decode() {
    let limits = TableLimits::default();
    let mut runtime = TableRuntime::new(limits);
    runtime.decode_xlsx(ONE, "Clientes", clients()).unwrap();
    let left = runtime.remaining();
    let exact = TableLimits {
        operations: 1,
        input_bytes: ONE.len(),
        work: limits.work - left.work,
        materialized_bytes: limits.materialized_bytes - left.materialized_bytes,
        ..limits
    };
    let mut runtime = TableRuntime::new(exact);
    runtime.decode_xlsx(ONE, "Clientes", clients()).unwrap();
    let left = runtime.remaining();
    assert_eq!(left.work, 0);
    assert_eq!(left.materialized_bytes, 0);
    assert_eq!(left.input_bytes, 0);
    assert_eq!(left.operations, 0);
    for (limits, expected) in [
        (
            TableLimits {
                work: exact.work - 1,
                ..exact
            },
            TableRuntimeError::WorkLimit,
        ),
        (
            TableLimits {
                materialized_bytes: exact.materialized_bytes - 1,
                ..exact
            },
            TableRuntimeError::MaterializationLimit,
        ),
        (
            TableLimits {
                input_bytes: exact.input_bytes - 1,
                ..exact
            },
            TableRuntimeError::InputLimit,
        ),
    ] {
        let mut runtime = TableRuntime::new(limits);
        assert_eq!(
            runtime.decode_xlsx(ONE, "Clientes", clients()).unwrap_err(),
            expected
        );
    }
}

#[test]
fn cumulative_input_and_operations_are_shared_across_formats() {
    let mut runtime = TableRuntime::new(TableLimits {
        operations: 4,
        input_bytes: ONE.len() + CSV.len() + JSON.len(),
        ..TableLimits::default()
    });
    runtime.decode_xlsx(ONE, "Clientes", clients()).unwrap();
    runtime.decode_json(JSON.as_bytes(), clients()).unwrap();
    runtime
        .decode(CSV.as_bytes(), clients(), Separator::default())
        .unwrap();
    assert_eq!(runtime.remaining().input_bytes, 0);
    assert_eq!(
        runtime.decode_xlsx(ONE, "Clientes", clients()).unwrap_err(),
        TableRuntimeError::InputLimit
    );
    assert_eq!(
        runtime.decode_xlsx(ONE, "Clientes", clients()).unwrap_err(),
        TableRuntimeError::OperationLimit
    );
}

#[test]
fn stream_failure_after_framing_does_not_refund_budget() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let before = runtime.remaining();
    let error = runtime
        .decode_xlsx(fixture!("physical/suffix"), "Clientes", clients())
        .unwrap_err();
    assert!(
        matches!(error, TableRuntimeError::Xlsx(XlsxError::Decode(e)) if e.kind == K::Guard(G::InvalidZip))
    );
    let after = runtime.remaining();
    assert_eq!(after.operations, before.operations - 1);
    assert!(after.input_bytes < before.input_bytes);
    assert!(after.work < before.work);
    assert!(after.materialized_bytes < before.materialized_bytes);
}

#[test]
fn runtime_handles_existing_maximum_row_fixture() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = runtime
        .decode_xlsx(fixture!("physical/writer_10000"), "Clientes", clients())
        .unwrap();
    assert_eq!(runtime.len(&table).unwrap(), 10_000);
    let active = runtime.filter_eq(&table, 3, Cell::Bool(true)).unwrap();
    assert_eq!(runtime.len(&active).unwrap(), 5_000);
}
