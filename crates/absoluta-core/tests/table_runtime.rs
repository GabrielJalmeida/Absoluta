use absoluta_core::ScalarType;
use absoluta_core::table::{Cell, ColumnSpec, ErrorKind, Schema, Separator};
use absoluta_core::table_runtime::{TableLimits, TableRuntime, TableRuntimeError, TableValue};

fn schema(columns: &[(&str, ScalarType)]) -> Schema {
    Schema::new(
        columns
            .iter()
            .map(|(name, kind)| ColumnSpec {
                name: (*name).to_owned(),
                kind: *kind,
            })
            .collect(),
    )
    .unwrap()
}

fn customers(runtime: &mut TableRuntime) -> TableValue {
    runtime
        .decode(
            "id,nome,idade,ativo\r\n0001,João,23,true\r\n0002,Maria,17,false\r\n0003,Ana,31,true\r\n"
                .as_bytes(),
            schema(&[
                ("id", ScalarType::Text),
                ("nome", ScalarType::Text),
                ("idade", ScalarType::Int),
                ("ativo", ScalarType::Bool),
            ]),
            Separator::default(),
        )
        .unwrap()
}

fn numbers(runtime: &mut TableRuntime) -> TableValue {
    runtime
        .decode(
            b"n\n1\n2\n1",
            schema(&[("n", ScalarType::Int)]),
            Separator::default(),
        )
        .unwrap()
}

fn error_kind(error: TableRuntimeError) -> ErrorKind {
    match error {
        TableRuntimeError::Data(error) => error.kind,
        other => panic!("expected data error, got {other:?}"),
    }
}

#[test]
fn pure_csv_pipeline_preserves_types_order_and_original() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let original = customers(&mut runtime);
    let copy = runtime.share(&original).unwrap();
    let filtered = runtime.filter_eq(&copy, 3, Cell::Bool(true)).unwrap();
    assert_eq!(original.schema(), filtered.schema());
    assert_eq!(runtime.len(&original).unwrap(), 3);
    assert_eq!(runtime.len(&copy).unwrap(), 3);
    assert_eq!(runtime.len(&filtered).unwrap(), 2);
    let actual = runtime.encode(&filtered, Separator::default()).unwrap();
    assert_eq!(
        actual,
        "id,nome,idade,ativo\n0001,João,23,true\n0003,Ana,31,true\n".as_bytes()
    );
    assert!(
        runtime
            .show(&original)
            .unwrap()
            .contains("\"0002\"\t\"Maria\"\t17\tfalse")
    );
}

#[test]
fn empty_result_retains_schema_and_serializes_header() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = numbers(&mut runtime);
    let none = runtime.filter_eq(&table, 0, Cell::Int(99)).unwrap();
    assert_eq!(runtime.len(&none).unwrap(), 0);
    assert_eq!(none.schema(), table.schema());
    assert_eq!(runtime.encode(&none, Separator::default()).unwrap(), b"n\n");
    assert_eq!(runtime.show(&none).unwrap(), "n\nRows: 0 (showing 0)\n");
}

#[test]
fn float_and_text_predicates_use_exact_scalar_types() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = runtime
        .decode(
            b"id;v\n0001;1.5\n0002;1.5\n0003;2.5",
            schema(&[("id", ScalarType::Text), ("v", ScalarType::Float)]),
            Separator::new(";").unwrap(),
        )
        .unwrap();
    let two = runtime
        .filter_eq(
            &table,
            1,
            Cell::Float(absoluta_core::FiniteFloat::new(1.5).unwrap()),
        )
        .unwrap();
    let one = runtime.filter_eq(&two, 0, Cell::Text("0002")).unwrap();
    assert_eq!(runtime.len(&two).unwrap(), 2);
    assert_eq!(
        runtime.encode(&one, Separator::new(";").unwrap()).unwrap(),
        b"id;v\n0002;1.5\n"
    );
    assert_eq!(
        error_kind(runtime.filter_eq(&table, 1, Cell::Int(1)).unwrap_err()),
        ErrorKind::IncompatibleType
    );
}

#[test]
fn filter_rejects_out_of_range_column() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = numbers(&mut runtime);
    assert_eq!(
        error_kind(
            runtime
                .filter_eq(&table, usize::MAX, Cell::Int(1))
                .unwrap_err()
        ),
        ErrorKind::UnknownColumn
    );
}

#[test]
fn runtime_cannot_use_values_from_another_session() {
    let mut first = TableRuntime::new(TableLimits::default());
    let mut second = TableRuntime::new(TableLimits::default());
    let table = numbers(&mut first);
    drop(first);
    assert_eq!(
        second.len(&table).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
    assert_eq!(
        second.share(&table).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
    assert_eq!(
        second.show(&table).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
    assert_eq!(
        second.encode(&table, Separator::default()).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
    assert_eq!(
        second.filter_eq(&table, 0, Cell::Int(1)).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
    assert_eq!(
        second.remaining().operations,
        TableLimits::default().operations - 5
    );
}

#[test]
fn oversized_limits_are_clamped() {
    let runtime = TableRuntime::new(TableLimits {
        operations: usize::MAX,
        input_bytes: usize::MAX,
        materialized_bytes: usize::MAX,
        work: usize::MAX,
        output_bytes: usize::MAX,
    });
    assert_eq!(runtime.remaining(), TableLimits::default());
}

#[test]
fn operations_are_cumulative_even_for_failures() {
    let mut runtime = TableRuntime::new(TableLimits {
        operations: 2,
        ..TableLimits::default()
    });
    let table = numbers(&mut runtime);
    assert!(runtime.filter_eq(&table, 9, Cell::Int(2)).is_err());
    assert_eq!(
        runtime.len(&table).unwrap_err(),
        TableRuntimeError::OperationLimit
    );
}

#[test]
fn input_budget_exact_and_not_refunded_on_malformed_input() {
    let mut runtime = TableRuntime::new(TableLimits {
        input_bytes: 7,
        ..TableLimits::default()
    });
    let error = runtime
        .decode(
            b"n\nwrong",
            schema(&[("n", ScalarType::Int)]),
            Separator::default(),
        )
        .unwrap_err();
    assert_eq!(error_kind(error), ErrorKind::InvalidCell);
    assert_eq!(runtime.remaining().input_bytes, 0);
    assert_eq!(
        runtime
            .decode(
                b"n\n1",
                schema(&[("n", ScalarType::Int)]),
                Separator::default()
            )
            .unwrap_err(),
        TableRuntimeError::InputLimit
    );
}

#[test]
fn decode_reserves_materialization_before_returning_a_value() {
    let mut runtime = TableRuntime::new(TableLimits {
        materialized_bytes: 1,
        ..TableLimits::default()
    });
    assert_eq!(
        runtime
            .decode(
                b"n\n1",
                schema(&[("n", ScalarType::Int)]),
                Separator::default()
            )
            .unwrap_err(),
        TableRuntimeError::MaterializationLimit
    );
}

#[test]
fn many_filters_cannot_exhaust_memory_without_exhausting_budget() {
    let mut reference = TableRuntime::new(TableLimits::default());
    let table = numbers(&mut reference);
    let after_read = reference.remaining().materialized_bytes;
    let filter = reference.filter_eq(&table, 0, Cell::Int(1)).unwrap();
    let after_filter = reference.remaining().materialized_bytes;
    let read_charge = TableLimits::default().materialized_bytes - after_read;
    let filter_charge = after_read - after_filter;
    drop(filter);
    let mut runtime = TableRuntime::new(TableLimits {
        materialized_bytes: read_charge + filter_charge,
        ..TableLimits::default()
    });
    let table = numbers(&mut runtime);
    let result = runtime.filter_eq(&table, 0, Cell::Int(1)).unwrap();
    drop(result);
    assert_eq!(runtime.remaining().materialized_bytes, 0);
    assert_eq!(
        runtime.filter_eq(&table, 0, Cell::Int(1)).unwrap_err(),
        TableRuntimeError::MaterializationLimit
    );
    assert_eq!(runtime.len(&table).unwrap(), 3);
}

#[test]
fn sharing_is_bounded_and_charges_no_cell_copy() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = customers(&mut runtime);
    let before = runtime.remaining().materialized_bytes;
    let alias = runtime.share(&table).unwrap();
    assert_eq!(before - runtime.remaining().materialized_bytes, 32);
    drop(table);
    assert_eq!(runtime.len(&alias).unwrap(), 3);
}

#[test]
fn work_is_charged_before_scan_and_filter() {
    let mut runtime = TableRuntime::new(TableLimits {
        work: 0,
        ..TableLimits::default()
    });
    assert_eq!(
        runtime
            .decode(
                b"n\n1",
                schema(&[("n", ScalarType::Int)]),
                Separator::default()
            )
            .unwrap_err(),
        TableRuntimeError::WorkLimit
    );
    let mut reference = TableRuntime::new(TableLimits::default());
    let _ = numbers(&mut reference);
    let read_charge = TableLimits::default().work - reference.remaining().work;
    let mut runtime = TableRuntime::new(TableLimits {
        work: read_charge,
        ..TableLimits::default()
    });
    let table = numbers(&mut runtime);
    assert_eq!(
        runtime.filter_eq(&table, 0, Cell::Int(1)).unwrap_err(),
        TableRuntimeError::WorkLimit
    );
}

#[test]
fn preview_limits_rows_and_truncates_utf8_without_splitting() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let text = format!("{}ç", "x".repeat(79));
    let mut csv = String::from("name\n");
    for _ in 0..11 {
        csv.push_str(&text);
        csv.push('\n');
    }
    let table = runtime
        .decode(
            csv.as_bytes(),
            schema(&[("name", ScalarType::Text)]),
            Separator::default(),
        )
        .unwrap();
    let preview = runtime.show(&table).unwrap();
    assert_eq!(preview.lines().count(), 12);
    assert!(preview.contains(&format!("\"{}…\"", "x".repeat(79))));
    assert!(preview.ends_with("Rows: 11 (showing 10)\n"));
    assert_eq!(runtime.len(&table).unwrap(), 11);
}

#[test]
fn preview_escapes_tabs_newlines_and_quotes() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = runtime
        .decode(
            b"name\n\"first\tline\n\"\"quoted\"\"\"\n",
            schema(&[("name", ScalarType::Text)]),
            Separator::default(),
        )
        .unwrap();
    let preview = runtime.show(&table).unwrap();
    assert_eq!(
        preview,
        "name\n\"first\\tline\\n\\\"quoted\\\"\"\nRows: 1 (showing 1)\n"
    );
}

#[test]
fn output_budget_shared_between_preview_and_csv() {
    let mut reference = TableRuntime::new(TableLimits::default());
    let table = numbers(&mut reference);
    let preview = reference.show(&table).unwrap();
    let csv = reference.encode(&table, Separator::default()).unwrap();
    let max = preview.len() + csv.len();
    let mut runtime = TableRuntime::new(TableLimits {
        output_bytes: max,
        ..TableLimits::default()
    });
    let table = numbers(&mut runtime);
    assert_eq!(runtime.show(&table).unwrap(), preview);
    assert_eq!(runtime.encode(&table, Separator::default()).unwrap(), csv);
    assert_eq!(runtime.remaining().output_bytes, 0);
    assert_eq!(
        runtime.show(&table).unwrap_err(),
        TableRuntimeError::OutputLimit
    );
    assert_eq!(
        runtime.encode(&table, Separator::default()).unwrap_err(),
        TableRuntimeError::OutputLimit
    );
}

#[test]
fn csv_budget_rejects_one_byte_over_and_never_exposes_partial_bytes() {
    let mut runtime = TableRuntime::new(TableLimits {
        output_bytes: 7,
        ..TableLimits::default()
    });
    let table = numbers(&mut runtime);
    assert_eq!(
        runtime.encode(&table, Separator::default()).unwrap_err(),
        TableRuntimeError::OutputLimit
    );
    assert_eq!(runtime.remaining().output_bytes, 7);
}

#[test]
fn spreadsheet_formula_is_still_rejected_by_encoder() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let table = runtime
        .decode(
            b"text\n=1+2",
            schema(&[("text", ScalarType::Text)]),
            Separator::default(),
        )
        .unwrap();
    assert!(runtime.show(&table).unwrap().contains("\"=1+2\""));
    let error = runtime.encode(&table, Separator::default()).unwrap_err();
    assert_eq!(error_kind(error), ErrorKind::FormulaRisk);
}

#[test]
fn filtered_formula_error_retains_original_record_provenance() {
    let mut runtime = TableRuntime::new(TableLimits::default());
    let original = runtime
        .decode(
            b"text,active\nplain,false\n=1+2,true\n",
            schema(&[("text", ScalarType::Text), ("active", ScalarType::Bool)]),
            Separator::default(),
        )
        .unwrap();
    let filtered = runtime.filter_eq(&original, 1, Cell::Bool(true)).unwrap();
    let failure = runtime.encode(&filtered, Separator::default()).unwrap_err();
    let TableRuntimeError::Data(error) = failure else {
        panic!("expected data error");
    };
    assert_eq!(error.kind, ErrorKind::FormulaRisk);
    assert_eq!(error.origin.unwrap().record, 3);
    assert_eq!(error.column, Some(1));
}
