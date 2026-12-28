use absoluta_core::table::{
    ErrorKind, JsonErrorKind, PREVIEW_CELL_BYTES, PREVIEW_ROWS, PreviewKind, Separator,
    inspect_csv, inspect_json, inspect_xlsx,
};

const ONE: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_1.xlsx");
const MANY: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_100.xlsx");
const BAD: &[u8] = include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/suffix.xlsx");
const FORMULA: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/formula_other_sheet.xlsx");

#[test]
fn csv_discovery_preserves_names_raw_values_and_explicit_separator() {
    let preview = inspect_csv(
        "id;Nome completo;Ativo\r\n0001;João;true\r\n0002;;false\r\n".as_bytes(),
        Separator::new(";").unwrap(),
    )
    .unwrap();
    let names: Vec<_> = preview.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["id", "Nome completo", "Ativo"]);
    assert_eq!(preview.total_rows, 2);
    assert_eq!(preview.rows[0][0].text, "0001");
    assert_eq!(preview.rows[1][1].text, "");
    assert_eq!(preview.columns[2].observed, [PreviewKind::Raw]);
}

#[test]
fn csv_header_only_and_bom() {
    let p = inspect_csv("\u{feff}id,nome\n".as_bytes(), Separator::default()).unwrap();
    assert_eq!(p.columns.len(), 2);
    assert_eq!(p.columns[0].name, "id");
    assert!(p.columns.iter().all(|c| c.observed.is_empty()));
    assert_eq!(p.total_rows, 0);
    assert!(p.rows.is_empty());
}

#[test]
fn csv_preview_truncates_at_utf8_boundary_and_counts_all_rows() {
    let long = format!("{}éZ", "a".repeat(PREVIEW_CELL_BYTES - 1));
    let mut source = format!("nome\n{long}\n");
    for _ in 0..20 {
        source.push_str("outra\n");
    }
    let p = inspect_csv(source.as_bytes(), Separator::default()).unwrap();
    assert_eq!(p.rows.len(), PREVIEW_ROWS);
    assert_eq!(p.total_rows, 21);
    assert_eq!(p.rows[0][0].text.len(), PREVIEW_CELL_BYTES - 1);
    assert!(p.rows[0][0].truncated);
    assert!(!p.rows[1][0].truncated);
}

#[test]
fn csv_discovery_rejects_ambiguous_headers_and_malformed_suffix() {
    for input in [
        "id,id\n1,2",
        "id,\n1,2",
        "id, \n1,2",
        "id,\"a\nb\"\n1,2",
        "id\n1,2",
    ] {
        assert!(inspect_csv(input.as_bytes(), Separator::default()).is_err());
    }
    let mut source = format!("id\n{}", "x\n".repeat(20));
    source.push_str("a\"b");
    assert_eq!(
        inspect_csv(source.as_bytes(), Separator::default())
            .unwrap_err()
            .kind,
        ErrorKind::MalformedQuote
    );
    let source = format!("id\n{}\u{202e}\n", "x\n".repeat(20));
    assert_eq!(
        inspect_csv(source.as_bytes(), Separator::default())
            .unwrap_err()
            .kind,
        ErrorKind::InvalidControl
    );
}

#[test]
fn csv_discovery_respects_column_and_row_limits() {
    let header = (0..129)
        .map(|i| format!("c{i}"))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        inspect_csv(header.as_bytes(), Separator::default())
            .unwrap_err()
            .kind,
        ErrorKind::ColumnLimit
    );
    let source = format!("x\n{}", "1\n".repeat(10_001));
    assert_eq!(
        inspect_csv(source.as_bytes(), Separator::default())
            .unwrap_err()
            .kind,
        ErrorKind::RowLimit
    );
}

#[test]
fn json_native_kinds_exact_numeric_spelling_order_and_null() {
    let p = inspect_json(
        br#"[{"b":"0001","a":9007199254740993,"active":true},{"active":false,"a":null,"b":""}]"#,
    )
    .unwrap();
    let names: Vec<_> = p.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["b", "a", "active"]);
    assert_eq!(p.rows[0][1].text, "9007199254740993");
    assert_eq!(p.rows[1][1].kind, PreviewKind::Null);
    assert_eq!(p.rows[1][0].kind, PreviewKind::Text);
    assert_eq!(p.rows[1][0].text, "");
    assert_eq!(
        p.columns[1].observed,
        [PreviewKind::Number, PreviewKind::Null]
    );
}

#[test]
fn json_observes_types_beyond_sample_and_never_infers_schema() {
    let mut records = vec![r#"{"x":1}"#; 11];
    records.push(r#"{"x":"one"}"#);
    let source = format!("[{}]", records.join(","));
    let p = inspect_json(source.as_bytes()).unwrap();
    assert_eq!(p.total_rows, 12);
    assert_eq!(p.rows.len(), PREVIEW_ROWS);
    assert_eq!(
        p.columns[0].observed,
        [PreviewKind::Number, PreviewKind::Text]
    );
    let empty = inspect_json(b"[]").unwrap();
    assert_eq!(empty.total_rows, 0);
    assert!(empty.columns.is_empty());
}

#[test]
fn json_rejects_duplicate_missing_unknown_nested_and_invalid_strings() {
    let duplicate = br#"[{"id":1,"\u0069d":2}]"#;
    assert_eq!(
        inspect_json(duplicate).unwrap_err().kind,
        JsonErrorKind::DuplicateField
    );
    for input in [
        r#"[{"x":1,"y":2},{"x":2}]"#,
        r#"[{"x":1},{"y":2}]"#,
        r#"[{"x":{"y":1}}]"#,
        r#"[{"x":"\uD800"}]"#,
        r#"[{"x":"\u001b"}]"#,
        r#"[{}]"#,
        r#"[{"x":1}] trailing"#,
    ] {
        assert!(inspect_json(input.as_bytes()).is_err(), "{input}");
    }
}

#[test]
fn json_decoded_utf8_truncation_and_error_after_preview() {
    let p = inspect_json(format!(r#"[{{"x":"{}"}}]"#, "é".repeat(50)).as_bytes()).unwrap();
    assert_eq!(p.rows[0][0].text.len(), PREVIEW_CELL_BYTES);
    assert!(p.rows[0][0].truncated);
    let source = format!("[{}{{\"x\":0,\"x\":2}}]", "{\"x\":1},".repeat(20));
    assert_eq!(
        inspect_json(source.as_bytes()).unwrap_err().kind,
        JsonErrorKind::DuplicateField
    );
}

#[test]
fn xlsx_lists_all_sheet_names_without_implicit_selection() {
    let p = inspect_xlsx(ONE, None).unwrap();
    assert_eq!(p.sheets, ["Clientes", "Outra"]);
    assert!(p.selected_sheet.is_none());
    assert!(p.table.is_none());
    assert!(inspect_xlsx(ONE, Some("clientes")).is_err());
}

#[test]
fn xlsx_explicit_sheet_keeps_native_categories_and_bounded_sample() {
    let p = inspect_xlsx(MANY, Some("Clientes")).unwrap();
    assert_eq!(p.selected_sheet.as_deref(), Some("Clientes"));
    let table = p.table.unwrap();
    assert_eq!(table.total_rows, 100);
    assert_eq!(table.rows.len(), PREVIEW_ROWS);
    assert_eq!(table.rows[0][0].text, "00001");
    assert_eq!(table.rows[0][1].text, "João & Ana");
    assert_eq!(table.rows[0][2].kind, PreviewKind::Number);
    assert_eq!(table.rows[0][3].kind, PreviewKind::Bool);
    assert_eq!(
        inspect_xlsx(ONE, Some("Outra"))
            .unwrap()
            .table
            .unwrap()
            .columns
            .len(),
        1
    );
}

#[test]
fn xlsx_metadata_cannot_bypass_package_or_other_sheet_formula_guards() {
    for bytes in [BAD, FORMULA] {
        for sheet in [None, Some("Clientes")] {
            assert!(inspect_xlsx(bytes, sheet).is_err());
        }
    }
}

#[test]
fn debug_preview_never_includes_document_payload() {
    let p = inspect_csv(b"private_header\nprivate_value\n", Separator::default()).unwrap();
    let debug = format!("{p:?}");
    assert!(!debug.contains("private_header"));
    assert!(!debug.contains("private_value"));
}
