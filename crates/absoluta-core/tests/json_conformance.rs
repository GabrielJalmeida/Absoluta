use absoluta_core::table::{
    Cell, ColumnSpec, MAX_CELLS, MAX_FIELD_BYTES, MAX_INPUT_BYTES, MAX_NAME_BYTES, MAX_ROWS,
    Schema, Separator, save_csv,
};
use absoluta_core::table::{JsonErrorKind as ErrorKind, read_json};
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

fn single(kind: ScalarType) -> Schema {
    schema(&[("v", kind)])
}

#[test]
fn preserves_typed_rows_and_normalizes_key_order() {
    let s = schema(&[
        ("id", ScalarType::Text),
        ("nome", ScalarType::Text),
        ("idade", ScalarType::Int),
        ("altura", ScalarType::Float),
        ("ativo", ScalarType::Bool),
    ]);
    let input = r#"[{"ativo":true,"altura":1.75,"idade":22,"nome":"João","\u0069d":"0001"},{"nome":"","id":"0002","idade":-1,"ativo":false,"altura":2}]"#;
    let rows = read_json(input.as_bytes(), s.clone()).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows.cell(0, 0), Some(Cell::Text("0001")));
    assert_eq!(rows.cell(0, 1), Some(Cell::Text("João")));
    assert_eq!(rows.cell(1, 1), Some(Cell::Text("")));
    assert_eq!(rows.cell(1, 2), Some(Cell::Int(-1)));
    assert_eq!(
        rows.cell(0, 3),
        Some(Cell::Float(FiniteFloat::new(1.75).unwrap()))
    );
    assert_eq!(rows.cell(1, 4), Some(Cell::Bool(false)));
    assert_eq!(rows.cell(2, 0), None);
    assert_eq!(rows.schema(), &s);
    assert_eq!(rows.origin(0).unwrap().record, 1);
    assert_eq!(rows.origin(1).unwrap().record, 2);
}

#[test]
fn empty_array_keeps_declared_schema() {
    let s = single(ScalarType::Text);
    let rows = read_json(b"[]", s.clone()).unwrap();
    assert!(rows.is_empty());
    assert_eq!(rows.schema(), &s);
    assert_eq!(rows.origin(0), None);
}

#[test]
fn rejects_plain_and_escaped_duplicate_keys() {
    for input in [
        r#"[{"v":"first","v":"secret"}]"#,
        r#"[{"v":"first","\u0076":"secret"}]"#,
    ] {
        let error = read_json(input.as_bytes(), single(ScalarType::Text)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::DuplicateField);
        assert_eq!(error.row, Some(1));
        assert_eq!(error.column, Some(1));
        assert!(!error.to_string().contains("secret"));
    }
}

#[test]
fn rejects_missing_extra_and_mismatched_case() {
    let s = single(ScalarType::Text);
    for (input, kind, column) in [
        (r#"[{}]"#, ErrorKind::MissingField, Some(1)),
        (
            r#"[{"v":"ok","secret":"payload"}]"#,
            ErrorKind::UnknownField,
            None,
        ),
        (r#"[{"V":"ok"}]"#, ErrorKind::UnknownField, None),
    ] {
        let e = read_json(input.as_bytes(), s.clone()).unwrap_err();
        assert_eq!(e.kind, kind);
        assert_eq!(e.row, Some(1));
        assert_eq!(e.column, column);
        assert!(!format!("{e:?} {e}").contains("secret"));
        assert!(!format!("{e:?} {e}").contains("payload"));
    }
    let input = format!(r#"[{{"{}":"a"}}]"#, "x".repeat(MAX_NAME_BYTES + 1));
    assert_eq!(
        read_json(input.as_bytes(), s).unwrap_err().kind,
        ErrorKind::FieldLimit
    );
}

#[test]
fn rejects_non_scalar_and_wrong_document_shapes() {
    for input in [
        "null",
        "{}",
        "true",
        "[null]",
        "[[]]",
        "[1]",
        "[{}] []",
        r#"[{"v":null}]"#,
        r#"[{"v":{}}]"#,
        r#"[{"v":[]}]"#,
        r#"[{"v":{"nested":1}}]"#,
    ] {
        assert!(
            read_json(input.as_bytes(), single(ScalarType::Text)).is_err(),
            "{input}"
        );
    }
    let e = read_json(br#"[{"v":[1]}]"#, single(ScalarType::Int)).unwrap_err();
    assert_eq!(e.kind, ErrorKind::DepthLimit);
}

#[test]
fn rejects_malformed_json_and_trailing_content() {
    for input in [
        "",
        "[",
        "[}",
        "[,]",
        "[{},]",
        r#"[{"v":"a",}]"#,
        r#"[{"v":"bad\q"}]"#,
        r#"[{"v":"\uD800"}]"#,
        r#"[{"v":"a"}] trailing"#,
        r#"[/*comment*/{"v":"a"}]"#,
        r#"[{"v":"ok"} {"v":"other"}]"#,
    ] {
        assert!(
            read_json(input.as_bytes(), single(ScalarType::Text)).is_err(),
            "{input}"
        );
    }
}

#[test]
fn utf8_bom_and_structure_inside_strings() {
    let input = "\u{feff}[{\"v\":\"[{}] \\\" \\\\ café\"}]";
    let rows = read_json(input.as_bytes(), single(ScalarType::Text)).unwrap();
    assert_eq!(rows.cell(0, 0), Some(Cell::Text("[{}] \" \\ café")));
    assert_eq!(
        read_json(b"[\xff]", single(ScalarType::Text))
            .unwrap_err()
            .kind,
        ErrorKind::InvalidUtf8
    );
    assert!(read_json("\u{feff}\u{feff}[]".as_bytes(), single(ScalarType::Text)).is_err());
}

#[test]
fn no_type_coercion_or_null() {
    for (kind, raw) in [
        (ScalarType::Int, "\"1\""),
        (ScalarType::Int, "1.0"),
        (ScalarType::Int, "1e0"),
        (ScalarType::Int, "true"),
        (ScalarType::Float, "\"1.5\""),
        (ScalarType::Bool, "1"),
        (ScalarType::Bool, "\"true\""),
        (ScalarType::Text, "1"),
        (ScalarType::Text, "false"),
        (ScalarType::Text, "null"),
        (ScalarType::Bool, "null"),
    ] {
        let input = format!(r#"[{{"v":{raw}}}]"#);
        assert_eq!(
            read_json(input.as_bytes(), single(kind)).unwrap_err().kind,
            ErrorKind::InvalidCell,
            "{raw}"
        );
    }
}

#[test]
fn integer_limits_and_lexical_grammar() {
    let s = single(ScalarType::Int);
    let rows = read_json(
        br#"[{"v":-9223372036854775808},{"v":9223372036854775807}]"#,
        s.clone(),
    )
    .unwrap();
    assert_eq!(rows.cell(0, 0), Some(Cell::Int(i64::MIN)));
    assert_eq!(rows.cell(1, 0), Some(Cell::Int(i64::MAX)));
    for raw in ["9223372036854775808", "-9223372036854775809", "01", "+1"] {
        let input = format!(r#"[{{"v":{raw}}}]"#);
        assert!(read_json(input.as_bytes(), s.clone()).is_err());
    }
}

#[test]
fn float_precision_policy_rejects_lossy_integer_tokens() {
    let s = single(ScalarType::Float);
    let rows = read_json(
        br#"[{"v":9007199254740992},{"v":-9223372036854775808},{"v":-0},{"v":0.1},{"v":1e-3}]"#,
        s.clone(),
    )
    .unwrap();
    assert_eq!(
        rows.cell(0, 0),
        Some(Cell::Float(FiniteFloat::new(9007199254740992.0).unwrap()))
    );
    assert_eq!(
        rows.cell(2, 0),
        Some(Cell::Float(FiniteFloat::new(0.0).unwrap()))
    );
    assert_eq!(
        rows.cell(3, 0),
        Some(Cell::Float(FiniteFloat::new(0.1).unwrap()))
    );
    assert_eq!(
        rows.cell(4, 0),
        Some(Cell::Float(FiniteFloat::new(0.001).unwrap()))
    );
    for raw in [
        "9007199254740993",
        "9223372036854775807",
        "9223372036854775808",
    ] {
        let input = format!(r#"[{{"v":{raw}}}]"#);
        assert_eq!(
            read_json(input.as_bytes(), s.clone()).unwrap_err().kind,
            ErrorKind::InvalidCell
        );
    }
}

#[test]
fn finite_float_extremes_and_reject_underflow() {
    let s = single(ScalarType::Float);
    let rows = read_json(
        br#"[{"v":1.7976931348623157e308},{"v":5e-324},{"v":-0.0}]"#,
        s.clone(),
    )
    .unwrap();
    assert_eq!(
        rows.cell(0, 0),
        Some(Cell::Float(FiniteFloat::new(f64::MAX).unwrap()))
    );
    assert_eq!(
        rows.cell(1, 0),
        Some(Cell::Float(FiniteFloat::new(f64::from_bits(1)).unwrap()))
    );
    for raw in ["1e309", "-1e-999", "NaN", "Infinity", "-Infinity"] {
        let input = format!(r#"[{{"v":{raw}}}]"#);
        assert!(read_json(input.as_bytes(), s.clone()).is_err());
    }
}

#[test]
fn control_policy_and_literal_formula_text() {
    let s = single(ScalarType::Text);
    let rows = read_json(br#"[{"v":"\tline\nline\r"},{"v":"=1+2"}]"#, s.clone()).unwrap();
    assert_eq!(rows.cell(0, 0), Some(Cell::Text("\tline\nline\r")));
    assert_eq!(rows.cell(1, 0), Some(Cell::Text("=1+2")));
    for input in [r#"[{"v":"\u001bsecret"}]"#, r#"[{"v":"\u202esecret"}]"#] {
        let err = read_json(input.as_bytes(), s.clone()).unwrap_err();
        assert_eq!(err.kind, ErrorKind::InvalidControl);
        assert!(!err.to_string().contains("secret"));
    }
}

#[test]
fn input_and_decoded_field_limits() {
    let mut input = b"[]".to_vec();
    input.resize(MAX_INPUT_BYTES, b' ');
    assert!(read_json(&input, single(ScalarType::Text)).is_ok());
    input.push(b' ');
    assert_eq!(
        read_json(&input, single(ScalarType::Text))
            .unwrap_err()
            .kind,
        ErrorKind::InputLimit
    );

    let exact = "é".repeat(MAX_FIELD_BYTES / 2);
    let valid = format!(r#"[{{"v":"{exact}"}}]"#);
    assert!(read_json(valid.as_bytes(), single(ScalarType::Text)).is_ok());
    let invalid = format!(r#"[{{"v":"{exact}a"}}]"#);
    assert_eq!(
        read_json(invalid.as_bytes(), single(ScalarType::Text))
            .unwrap_err()
            .kind,
        ErrorKind::FieldLimit
    );
}

#[test]
fn exact_row_limit_and_error_in_last_record() {
    let s = single(ScalarType::Bool);
    let input = format!("[{}]", vec![r#"{"v":true}"#; MAX_ROWS].join(","));
    assert_eq!(
        read_json(input.as_bytes(), s.clone()).unwrap().len(),
        MAX_ROWS
    );
    let input = format!("[{}]", vec![r#"{"v":true}"#; MAX_ROWS + 1].join(","));
    let e = read_json(input.as_bytes(), s.clone()).unwrap_err();
    assert_eq!(e.kind, ErrorKind::RowLimit);
    assert_eq!(e.row, Some(MAX_ROWS + 1));
    let e = read_json(br#"[{"v":true},{"v":"payload"}]"#, s).unwrap_err();
    assert_eq!(e.row, Some(2));
    assert_eq!(e.column, Some(1));
    assert!(!format!("{e:?}").contains("payload"));
}

#[test]
fn exact_cell_limit_below_input_and_row_limits() {
    let names: Vec<String> = (b'a'..=b'p').map(|b| char::from(b).to_string()).collect();
    let specs: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), ScalarType::Text))
        .collect();
    let s = schema(&specs);
    let fields: Vec<_> = names.iter().map(|name| format!(r#""{name}":"""#)).collect();
    let row = format!("{{{}}}", fields.join(","));
    let count = MAX_CELLS / names.len();
    let input = format!("[{}]", vec![row.as_str(); count].join(","));
    assert_eq!(read_json(input.as_bytes(), s.clone()).unwrap().len(), count);
    let input = format!("[{}]", vec![row.as_str(); count + 1].join(","));
    assert!(input.len() < MAX_INPUT_BYTES);
    assert_eq!(
        read_json(input.as_bytes(), s).unwrap_err().kind,
        ErrorKind::CellLimit
    );
}

#[test]
fn canonical_column_storage_preserves_json_origin_through_filter() {
    let schema = schema(&[("id", ScalarType::Text), ("ativo", ScalarType::Bool)]);
    let input = "\u{feff}[\r\n  {\"id\":\"α{β}\",\"ativo\":false},\r\n  {\"ativo\":true,\"id\":\"0002\"}\r\n]";
    let table = read_json(input.as_bytes(), schema).unwrap();
    assert_eq!(table.origin(0).unwrap().byte, input.find('{').unwrap());
    assert_eq!(table.origin(0).unwrap().line, 2);
    let origin = table.origin(1).unwrap();
    assert_eq!(origin.byte, input.find("{\"ativo\":true").unwrap());
    assert_eq!(origin.line, 3);
    assert_eq!(origin.record, 2);
    let filtered = table.filter_eq("ativo", Cell::Bool(true)).unwrap();
    assert_eq!(filtered.origin(0), Some(origin));
    assert_eq!(
        save_csv(&filtered, Separator::default()).unwrap(),
        b"id,ativo\n0002,true\n"
    );
    assert_eq!(table.len(), 2);
}

#[test]
fn json_formula_like_text_can_be_read_but_csv_export_refuses_it() {
    let table = read_json(br#"[{"v":"=1+2"}]"#, single(ScalarType::Text)).unwrap();
    assert_eq!(table.cell(0, 0), Some(Cell::Text("=1+2")));
    assert_eq!(
        save_csv(&table, Separator::default()).unwrap_err().kind,
        absoluta_core::table::ErrorKind::FormulaRisk
    );
}

#[test]
fn json_schema_key_order_is_independent_of_input_order() {
    let s = schema(&[("z", ScalarType::Int), ("a", ScalarType::Text)]);
    let a = read_json(br#"[{"a":"0007","z":2}]"#, s.clone()).unwrap();
    let b = read_json(br#"[{"z":2,"a":"0007"}]"#, s).unwrap();
    assert_eq!(a, b);
    assert_eq!(
        save_csv(&a, Separator::default()).unwrap(),
        b"z,a\n2,0007\n"
    );
}
