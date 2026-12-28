use absoluta_xlsx_poc::{
    Column, DecodeErrorKind as K, GuardError, Scalar as V, ScalarType as T, read_table,
};

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("fixtures/typed/", $name, ".xlsx"))
    };
}
fn col(name: &str, kind: T) -> Column {
    Column {
        name: name.to_owned(),
        kind,
    }
}
fn clients() -> Vec<Column> {
    vec![
        col("id", T::Text),
        col("nome", T::Text),
        col("idade", T::Int),
        col("ativo", T::Bool),
    ]
}
fn single(kind: T) -> Vec<Column> {
    vec![col("v", kind)]
}

macro_rules! rejects {
    ($test:ident, $file:literal, $schema:expr, $kind:expr) => {
        #[test]
        fn $test() {
            let error = read_table(fixture!($file), "Clientes", &$schema).unwrap_err();
            assert_eq!(error.kind, $kind);
        }
    };
}

#[test]
fn reads_real_openpyxl_xml_and_preserves_native_types() {
    let table = read_table(
        include_bytes!("fixtures/openpyxl.xlsx"),
        "Clientes",
        &clients(),
    )
    .unwrap();
    assert_eq!(table.columns(), clients().as_slice());
    assert_eq!(table.len(), 1);
    assert_eq!(table.sheet_row(0), Some(2));
    assert_eq!(table.sheet_row(1), None);
    assert_eq!(table.cell(0, 0), Some(&V::Text("0001".into())));
    assert_eq!(table.cell(0, 1), Some(&V::Text("João & Ana".into())));
    assert_eq!(table.cell(0, 2), Some(&V::Int(22)));
    assert_eq!(table.cell(0, 3), Some(&V::Bool(true)));
}

#[test]
fn explicit_sheet_uses_relationship_not_position() {
    let table = read_table(
        fixture!("swapped_relations"),
        "Clientes",
        &[col("id", T::Text)],
    )
    .unwrap();
    assert_eq!(table.cell(0, 0), Some(&V::Text("0002".into())));
    let table = read_table(fixture!("swapped_relations"), "Outra", &clients()).unwrap();
    assert_eq!(table.cell(0, 0), Some(&V::Text("0001".into())));
}

#[test]
fn only_exact_sheet_name_is_accepted() {
    for name in ["clientes", "Ausente", ""] {
        assert_eq!(
            read_table(fixture!("literal_text"), name, &clients())
                .unwrap_err()
                .kind,
            K::SheetNotFound
        );
    }
}

#[test]
fn rejects_invalid_schema_before_package() {
    for schema in [
        vec![],
        vec![col("x", T::Int), col("x", T::Text)],
        vec![col("1x", T::Text)],
    ] {
        assert_eq!(
            read_table(b"", "Clientes", &schema).unwrap_err().kind,
            K::Schema
        );
    }
}

#[test]
fn header_only_preserves_schema() {
    let table = read_table(fixture!("header_only"), "Clientes", &clients()).unwrap();
    assert!(table.is_empty());
    assert_eq!(table.columns(), clients().as_slice());
}

#[test]
fn literal_na_null_and_zero_padding_preserved() {
    let table = read_table(fixture!("literal_text"), "Clientes", &clients()).unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table.cell(0, 0), Some(&V::Text("0001".into())));
    assert_eq!(table.cell(0, 1), Some(&V::Text("NA".into())));
    assert_eq!(table.cell(1, 1), Some(&V::Text("NULL".into())));
    assert_eq!(table.cell(1, 3), Some(&V::Bool(false)));
}

#[test]
fn explicit_inline_empty_and_integral_scientific_notation() {
    let table = read_table(fixture!("explicit_empty"), "Clientes", &clients()).unwrap();
    assert_eq!(table.cell(0, 1), Some(&V::Text(String::new())));
    assert_eq!(table.cell(0, 2), Some(&V::Int(-25)));
}

#[test]
fn plain_shared_text_and_explicit_empty() {
    let table = read_table(fixture!("shared"), "Clientes", &clients()).unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table.cell(0, 0), Some(&V::Text("0001".into())));
    assert_eq!(table.cell(0, 1), Some(&V::Text("NA".into())));
    assert_eq!(table.cell(1, 1), Some(&V::Text(String::new())));
}

#[test]
fn integer_limit_and_float_normalization() {
    let table = read_table(
        fixture!("numbers"),
        "Clientes",
        &[col("i", T::Int), col("f", T::Float)],
    )
    .unwrap();
    assert_eq!(table.cell(0, 0), Some(&V::Int(999999999999999)));
    assert!(matches!(table.cell(0,1), Some(V::Float(f)) if f.to_bits() == 0.0_f64.to_bits()));
    assert_eq!(table.cell(1, 0), Some(&V::Int(-25)));
    assert_eq!(table.cell(1, 1), Some(&V::Float(125.0)));
}

#[test]
fn exact_text_field_limit_and_repeated_text_budget() {
    let table = read_table(fixture!("field_exact"), "Clientes", &single(T::Text)).unwrap();
    assert!(
        matches!(table.cell(0,0), Some(V::Text(s)) if s.len()==65536 && s.chars().count()==32768)
    );
    let table = read_table(fixture!("text_budget_exact"), "Clientes", &single(T::Text)).unwrap();
    assert_eq!(table.len(), 16);
}

#[test]
fn xml_line_endings_and_character_references_preserved() {
    let table = read_table(fixture!("line_normalization"), "Clientes", &single(T::Text)).unwrap();
    assert_eq!(table.cell(0, 0), Some(&V::Text("a\nb\rc".into())));
}

#[test]
fn error_has_coordinate_and_no_payload() {
    let error = read_table(fixture!("id_number"), "Clientes", &clients()).unwrap_err();
    assert_eq!(error.kind, K::InvalidCell);
    assert_eq!(error.row, Some(2));
    assert_eq!(error.column, Some(1));
    assert_eq!(error.to_string(), "InvalidCell at row 2, column 1");
}

#[test]
fn guard_still_rejects_formula_in_unselected_sheet() {
    let error = read_table(
        include_bytes!("fixtures/formula_other_sheet.xlsx"),
        "Clientes",
        &clients(),
    )
    .unwrap_err();
    assert_eq!(error.kind, K::Guard(GuardError::Formula));
}

rejects!(
    rejects_shared_index,
    "shared_bad_index",
    clients(),
    K::SharedString
);
rejects!(
    rejects_shared_ref_count,
    "shared_wrong_count",
    clients(),
    K::SharedString
);
rejects!(
    rejects_shared_unique_count,
    "shared_wrong_unique",
    clients(),
    K::SharedString
);
rejects!(
    requires_shared_part,
    "shared_missing",
    single(T::Text),
    K::SharedString
);
rejects!(rejects_wrong_headers, "header_wrong", clients(), K::Header);
rejects!(rejects_numeric_id, "id_number", clients(), K::InvalidCell);
rejects!(rejects_text_bool, "bool_text", clients(), K::InvalidCell);
rejects!(
    rejects_invalid_bool,
    "bool_invalid",
    clients(),
    K::InvalidCell
);
rejects!(
    rejects_missing_text,
    "missing_cell",
    clients(),
    K::MissingCell
);
rejects!(rejects_short_row, "short_row", clients(), K::MissingCell);
rejects!(
    rejects_long_row,
    "long_row",
    single(T::Text),
    K::InvalidWidth
);
rejects!(rejects_row_gap, "row_gap", single(T::Text), K::Coordinate);
rejects!(
    rejects_duplicate_cell,
    "duplicate_cell",
    single(T::Text),
    K::Coordinate
);
rejects!(
    rejects_cell_in_wrong_row,
    "wrong_row",
    single(T::Text),
    K::Coordinate
);
rejects!(
    rejects_dimension_disagreement,
    "dimension_mismatch",
    clients(),
    K::Dimension
);
rejects!(
    rejects_column_outside_limit,
    "column_limit",
    single(T::Text),
    K::ColumnLimit
);
rejects!(
    rejects_row_outside_limit,
    "row_limit",
    single(T::Text),
    K::RowLimit
);
rejects!(
    rejects_style_index,
    "invalid_style",
    single(T::Int),
    K::Style
);
rejects!(rejects_date_style, "date_style", single(T::Int), K::Style);
rejects!(
    rejects_money_style,
    "money_style",
    single(T::Float),
    K::Style
);
rejects!(
    rejects_inherited_style,
    "inherited_style",
    single(T::Int),
    K::Style
);
rejects!(
    rejects_native_date,
    "date_cell",
    single(T::Text),
    K::UnsupportedCell
);
rejects!(
    rejects_rich_text,
    "rich_text",
    single(T::Text),
    K::UnsupportedCell
);
rejects!(
    rejects_spreadsheet_escape,
    "escaped_text",
    single(T::Text),
    K::UnsupportedCell
);
rejects!(
    rejects_bidi_control,
    "control_text",
    single(T::Text),
    K::InvalidControl
);
rejects!(
    rejects_namespace_rebinding,
    "rebinding",
    single(T::Text),
    K::XmlProfile
);
rejects!(
    rejects_merged_cells,
    "merged",
    single(T::Text),
    K::UnsupportedCell
);
rejects!(
    rejects_inherited_row_style,
    "row_style",
    single(T::Int),
    K::Style
);
rejects!(
    rejects_integer_beyond_15_digits,
    "too_precise_int",
    single(T::Int),
    K::InvalidCell
);
rejects!(
    rejects_fraction_rounding_into_int,
    "fraction_to_int",
    single(T::Int),
    K::InvalidCell
);
rejects!(
    rejects_float_underflow,
    "underflow",
    single(T::Float),
    K::InvalidCell
);
rejects!(
    rejects_float_overflow,
    "overflow",
    single(T::Float),
    K::InvalidCell
);
rejects!(
    rejects_field_over_limit,
    "field_over",
    single(T::Text),
    K::FieldLimit
);
rejects!(
    rejects_shared_text_expansion,
    "text_budget_over",
    single(T::Text),
    K::TextBudget
);
rejects!(
    rejects_invalid_other_sheet,
    "bad_other_sheet",
    clients(),
    K::Coordinate
);
rejects!(
    rejects_duplicate_numeric_sheet_id,
    "duplicate_sheet_id",
    clients(),
    K::Guard(GuardError::InvalidRelationship)
);
