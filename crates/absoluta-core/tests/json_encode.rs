use absoluta_core::table::{
    Cell, ColumnSpec, JsonErrorKind, MAX_OUTPUT_BYTES, Schema, Separator, Table, read_csv,
    read_json, save_csv, save_json, save_json_bounded,
};
use absoluta_core::{FiniteFloat, ScalarType};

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

fn assert_same_cells(a: &Table, b: &Table) {
    assert_eq!(a.schema(), b.schema());
    assert_eq!(a.len(), b.len());
    for row in 0..a.len() {
        for column in 0..a.schema().columns().len() {
            assert_eq!(a.cell(row, column), b.cell(row, column));
        }
    }
}

#[test]
fn csv_filter_encodes_in_schema_order_and_preserves_ids() {
    let s = schema(&[
        ("id", ScalarType::Text),
        ("nome", ScalarType::Text),
        ("idade", ScalarType::Int),
        ("altura", ScalarType::Float),
        ("ativo", ScalarType::Bool),
    ]);
    let csv = read_csv(
        "id;nome;idade;altura;ativo\r\n0001;João;22;1.75;true\r\n0002;Ana;31;2;false\r\n0003;Maria;26;2;true\r\n".as_bytes(),
        s.clone(), Separator::new(";").unwrap(),
    ).unwrap();
    let filtered = csv.filter_eq("ativo", Cell::Bool(true)).unwrap();
    let output = save_json(&filtered).unwrap();
    assert_eq!(output, r#"[{"id":"0001","nome":"João","idade":22,"altura":1.75,"ativo":true},{"id":"0003","nome":"Maria","idade":26,"altura":2.0,"ativo":true}]"#.as_bytes());
    assert_same_cells(&filtered, &read_json(&output, s).unwrap());
    assert_eq!(csv.len(), 3);
}

#[test]
fn exact_integer_and_binary64_extremes_roundtrip() {
    let s = schema(&[("n", ScalarType::Int), ("f", ScalarType::Float)]);
    let table = read_json(
        br#"[{"n":-9223372036854775808,"f":1.7976931348623157e308},{"n":9223372036854775807,"f":5e-324},{"n":0,"f":-0.0},{"n":1,"f":1e20}]"#,
        s.clone(),
    ).unwrap();
    let bytes = save_json(&table).unwrap();
    let decoded = read_json(&bytes, s).unwrap();
    assert_same_cells(&table, &decoded);
    assert_eq!(decoded.cell(0, 0), Some(Cell::Int(i64::MIN)));
    assert_eq!(decoded.cell(1, 0), Some(Cell::Int(i64::MAX)));
    assert_eq!(
        decoded.cell(0, 1),
        Some(Cell::Float(FiniteFloat::new(f64::MAX).unwrap()))
    );
    assert_eq!(
        decoded.cell(1, 1),
        Some(Cell::Float(FiniteFloat::new(f64::from_bits(1)).unwrap()))
    );
    assert_eq!(
        decoded.cell(2, 1),
        Some(Cell::Float(FiniteFloat::new(0.0).unwrap()))
    );
    assert_eq!(save_json(&decoded).unwrap(), bytes);
}

#[test]
fn escaped_text_unicode_and_empty_fields_roundtrip() {
    let s = schema(&[("v", ScalarType::Text)]);
    let table = read_json(
        r#"[{"v":"João \"quoted\" \\ path\tline\r\nα"},{"v":""},{"v":"0007"},{"v":"[{}]"}]"#
            .as_bytes(),
        s.clone(),
    )
    .unwrap();
    let out = save_json(&table).unwrap();
    assert_eq!(
        out,
        r#"[{"v":"João \"quoted\" \\ path\tline\r\nα"},{"v":""},{"v":"0007"},{"v":"[{}]"}]"#
            .as_bytes()
    );
    assert_same_cells(&table, &read_json(&out, s).unwrap());
}

#[test]
fn empty_and_filtered_empty_keep_schema_outside_json_bytes() {
    let s = schema(&[("v", ScalarType::Bool)]);
    for input in [b"[]".as_slice(), br#"[{"v":false}]"#.as_slice()] {
        let table = read_json(input, s.clone()).unwrap();
        let empty = table.filter_eq("v", Cell::Bool(true)).unwrap();
        let bytes = save_json(&empty).unwrap();
        assert_eq!(bytes, b"[]");
        assert_eq!(read_json(&bytes, s.clone()).unwrap().schema(), &s);
        assert_eq!(save_csv(&empty, Separator::default()).unwrap(), b"v\n");
    }
}

#[test]
fn output_is_deterministic_and_independent_of_input_key_order() {
    let s = schema(&[("z", ScalarType::Int), ("a", ScalarType::Text)]);
    let a = read_json(br#"[{"a":"A","z":2},{"z":1,"a":"B"}]"#, s.clone()).unwrap();
    let b = read_json(br#"[{"z":2,"a":"A"},{"a":"B","z":1}]"#, s).unwrap();
    assert_eq!(
        save_json(&a).unwrap(),
        br#"[{"z":2,"a":"A"},{"z":1,"a":"B"}]"#
    );
    assert_eq!(save_json(&a).unwrap(), save_json(&b).unwrap());
}

#[test]
fn formula_like_text_is_literal_json_not_spreadsheet_output() {
    let s = schema(&[("v", ScalarType::Text)]);
    let table = read_csv(b"v\n=1+2\n", s.clone(), Separator::default()).unwrap();
    let json = save_json(&table).unwrap();
    assert_eq!(json, br#"[{"v":"=1+2"}]"#);
    let decoded = read_json(&json, s).unwrap();
    assert_eq!(decoded.cell(0, 0), Some(Cell::Text("=1+2")));
    assert_eq!(
        save_csv(&decoded, Separator::default()).unwrap_err().kind,
        absoluta_core::table::ErrorKind::FormulaRisk
    );
}

#[test]
fn bounded_json_write_all_or_error_including_exact_edge() {
    let s = schema(&[("v", ScalarType::Text)]);
    let table = read_json(br#"[{"v":"a\nb\t\"c"}]"#, s).unwrap();
    let expected = save_json(&table).unwrap();
    assert_eq!(save_json_bounded(&table, expected.len()).unwrap(), expected);
    assert_eq!(
        save_json_bounded(&table, expected.len() - 1)
            .unwrap_err()
            .kind,
        JsonErrorKind::OutputLimit
    );
    assert_eq!(
        save_json_bounded(&table, 0).unwrap_err().kind,
        JsonErrorKind::OutputLimit
    );
}

#[test]
fn csv_can_expand_beyond_json_ceiling_and_user_cannot_raise_it() {
    let names: Vec<String> = (0..16).map(|i| format!("column_{i:02}")).collect();
    let specs: Vec<_> = names
        .iter()
        .map(|n| (n.as_str(), ScalarType::Text))
        .collect();
    let mut csv = names.join(",");
    csv.push('\n');
    csv.push_str(&format!("{}\n", ",".repeat(names.len() - 1)).repeat(8000));
    assert!(csv.len() < MAX_OUTPUT_BYTES);
    let table = read_csv(csv.as_bytes(), schema(&specs), Separator::default()).unwrap();
    assert_eq!(
        save_json(&table).unwrap_err().kind,
        JsonErrorKind::OutputLimit
    );
    assert_eq!(
        save_json_bounded(&table, usize::MAX).unwrap_err().kind,
        JsonErrorKind::OutputLimit
    );
}

#[test]
fn roundtrip_fixture_with_comma_quotes_and_exponent() {
    let s = schema(&[
        ("id", ScalarType::Text),
        ("value", ScalarType::Float),
        ("ok", ScalarType::Bool),
    ]);
    let json = read_json(br#"[{"id":"comma,quote\"","value":1e-20,"ok":true},{"id":"00042","value":-2.5,"ok":false}]"#, s.clone()).unwrap();
    let csv_bytes = save_csv(&json, Separator::default()).unwrap();
    let csv = read_csv(&csv_bytes, s.clone(), Separator::default()).unwrap();
    assert_same_cells(&json, &csv);
    assert_same_cells(&csv, &read_json(&save_json(&csv).unwrap(), s).unwrap());
}
