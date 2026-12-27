//! Compatibility smoke. Full conformance suite moved into absoluta-core.
use absoluta_core::ScalarType;
use absoluta_csv_poc::{Cell, ColumnSpec, Schema, Separator, read_csv};

#[test]
fn historical_entrypoint_uses_canonical_core() {
    let schema = Schema::new(vec![ColumnSpec {
        name: "id".into(),
        kind: ScalarType::Text,
    }])
    .unwrap();
    let table = read_csv(b"id\n00042", schema, Separator::default()).unwrap();
    assert_eq!(table.cell(0, 0), Some(Cell::Text("00042")));
}
