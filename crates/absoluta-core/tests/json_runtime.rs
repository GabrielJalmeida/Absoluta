use absoluta_core::ScalarType;
use absoluta_core::table::{Cell, ColumnSpec, JsonErrorKind, Schema, Separator};
use absoluta_core::table_runtime::{TableLimits, TableRuntime, TableRuntimeError};

fn schema() -> Schema {
    Schema::new(vec![ColumnSpec {
        name: "v".into(),
        kind: ScalarType::Int,
    }])
    .unwrap()
}

#[test]
fn shared_runtime_uses_same_values_for_csv_and_json() {
    let mut rt = TableRuntime::new(TableLimits::default());
    let csv = rt
        .decode(b"v\n1\n2\n1\n", schema(), Separator::default())
        .unwrap();
    let json = rt
        .decode_json(br#"[{"v":1},{"v":2},{"v":1}]"#, schema())
        .unwrap();
    let a = rt.filter_eq(&csv, 0, Cell::Int(1)).unwrap();
    let b = rt.filter_eq(&json, 0, Cell::Int(1)).unwrap();
    assert_eq!(rt.len(&b).unwrap(), 2);
    assert_eq!(rt.show(&a).unwrap(), rt.show(&b).unwrap());
    assert_eq!(rt.encode(&b, Separator::default()).unwrap(), b"v\n1\n1\n");
    assert_eq!(rt.len(&json).unwrap(), 3);
    let alias = rt.share(&json).unwrap();
    assert_eq!(rt.len(&alias).unwrap(), 3);
    let mut foreign = TableRuntime::new(TableLimits::default());
    assert_eq!(
        foreign.len(&json).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
}

#[test]
fn json_and_csv_share_cumulative_input_and_operation_budget() {
    let csv = b"v\n1\n";
    let json = br#"[{"v":1}]"#;
    let mut rt = TableRuntime::new(TableLimits {
        input_bytes: csv.len() + json.len(),
        operations: 3,
        ..TableLimits::default()
    });
    rt.decode(csv, schema(), Separator::default()).unwrap();
    rt.decode_json(json, schema()).unwrap();
    assert_eq!(rt.remaining().input_bytes, 0);
    assert_eq!(
        rt.decode_json(json, schema()).unwrap_err(),
        TableRuntimeError::InputLimit
    );
    assert_eq!(
        rt.decode_json(json, schema()).unwrap_err(),
        TableRuntimeError::OperationLimit
    );
}

#[test]
fn charges_work_and_materialization_before_parsing() {
    for (limits, expected) in [
        (
            TableLimits {
                work: 0,
                ..TableLimits::default()
            },
            TableRuntimeError::WorkLimit,
        ),
        (
            TableLimits {
                materialized_bytes: 0,
                ..TableLimits::default()
            },
            TableRuntimeError::MaterializationLimit,
        ),
    ] {
        let mut rt = TableRuntime::new(limits);
        // Invalid JSON would yield a data error if parsing occurred first.
        assert_eq!(rt.decode_json(b"not json", schema()).unwrap_err(), expected);
        assert_eq!(rt.remaining().operations, limits.operations - 1);
    }
}

#[test]
fn failed_json_does_not_refund_any_reservation() {
    let mut rt = TableRuntime::new(TableLimits::default());
    let before = rt.remaining();
    let err = rt
        .decode_json(br#"[{"v":1},{"v":false}]"#, schema())
        .unwrap_err();
    let TableRuntimeError::Json(e) = err else {
        panic!("expected JSON diagnostic")
    };
    assert_eq!(e.kind, JsonErrorKind::InvalidCell);
    assert_eq!(e.row, Some(2));
    let after = rt.remaining();
    assert!(after.input_bytes < before.input_bytes);
    assert!(after.work < before.work);
    assert!(after.materialized_bytes < before.materialized_bytes);
    assert_eq!(after.operations, before.operations - 1);
    let ok = rt.decode_json(br#"[{"v":1}]"#, schema()).unwrap();
    assert_eq!(rt.len(&ok).unwrap(), 1);
}

#[test]
fn compact_many_rows_reserve_by_braces_not_newlines() {
    let input = format!("[{}]", vec![r#"{"v":1}"#; 300].join(","));
    let mut rt = TableRuntime::new(TableLimits {
        materialized_bytes: 4096,
        ..TableLimits::default()
    });
    assert_eq!(
        rt.decode_json(input.as_bytes(), schema()).unwrap_err(),
        TableRuntimeError::MaterializationLimit
    );
    let mut rt = TableRuntime::new(TableLimits::default());
    let table = rt.decode_json(input.as_bytes(), schema()).unwrap();
    assert_eq!(rt.len(&table).unwrap(), 300);
}

#[test]
fn json_and_csv_use_the_same_output_budget() {
    let expected_csv = b"v\n1\n";
    let expected_json = br#"[{"v":1}]"#;
    let mut rt = TableRuntime::new(TableLimits {
        output_bytes: expected_csv.len() + expected_json.len(),
        ..TableLimits::default()
    });
    let v = rt.decode_json(expected_json, schema()).unwrap();
    assert_eq!(rt.encode(&v, Separator::default()).unwrap(), expected_csv);
    assert_eq!(rt.encode_json(&v).unwrap(), expected_json);
    assert_eq!(rt.remaining().output_bytes, 0);
    assert_eq!(
        rt.encode_json(&v).unwrap_err(),
        TableRuntimeError::OutputLimit
    );
}

#[test]
fn foreign_table_and_work_budget_are_checked_before_json_encoding() {
    let mut rt = TableRuntime::new(TableLimits::default());
    let v = rt.decode_json(br#"[{"v":1}]"#, schema()).unwrap();
    let initial = TableLimits::default();
    let spent = initial.work - rt.remaining().work;
    let mut other = TableRuntime::new(TableLimits {
        work: spent,
        ..initial
    });
    assert_eq!(
        other.encode_json(&v).unwrap_err(),
        TableRuntimeError::ForeignValue
    );
    let local = other.decode_json(br#"[{"v":1}]"#, schema()).unwrap();
    assert_eq!(other.remaining().work, 0);
    assert_eq!(
        other.encode_json(&local).unwrap_err(),
        TableRuntimeError::WorkLimit
    );
}

#[test]
fn failed_output_does_not_consume_partial_bytes_but_costs_work_and_attempt() {
    let mut rt = TableRuntime::new(TableLimits {
        output_bytes: 2,
        ..TableLimits::default()
    });
    let v = rt.decode_json(br#"[{"v":1}]"#, schema()).unwrap();
    let before = rt.remaining();
    assert_eq!(
        rt.encode_json(&v).unwrap_err(),
        TableRuntimeError::OutputLimit
    );
    let after = rt.remaining();
    assert_eq!(after.output_bytes, before.output_bytes);
    assert_eq!(after.operations, before.operations - 1);
    assert!(after.work < before.work);
    let empty = rt.filter_eq(&v, 0, Cell::Int(2)).unwrap();
    assert_eq!(rt.encode_json(&empty).unwrap(), b"[]");
}

#[test]
fn json_preview_and_serialization_share_cumulative_output_limit() {
    let mut reference = TableRuntime::new(TableLimits::default());
    let value = reference.decode_json(br#"[{"v":1}]"#, schema()).unwrap();
    let preview = reference.show(&value).unwrap();
    let mut rt = TableRuntime::new(TableLimits {
        output_bytes: preview.len(),
        ..TableLimits::default()
    });
    let v = rt.decode_json(br#"[{"v":1}]"#, schema()).unwrap();
    assert_eq!(rt.show(&v).unwrap(), preview);
    assert_eq!(
        rt.encode_json(&v).unwrap_err(),
        TableRuntimeError::OutputLimit
    );
}
