use absoluta_xlsx_poc::{
    Column, DecodeErrorKind, GuardError, Scalar, ScalarType, inspect, read_table,
};

const SCHEMA: [(&str, ScalarType); 4] = [
    ("id", ScalarType::Text),
    ("nome", ScalarType::Text),
    ("idade", ScalarType::Int),
    ("ativo", ScalarType::Bool),
];

fn schema() -> Vec<Column> {
    SCHEMA
        .into_iter()
        .map(|(name, kind)| Column {
            name: name.to_owned(),
            kind,
        })
        .collect()
}

#[test]
fn rejects_trailing_bytes_inside_declared_stream_before_decoding() {
    let bytes = include_bytes!("fixtures/physical/suffix.xlsx");
    assert_eq!(inspect(bytes), Err(GuardError::InvalidZip));
    assert_eq!(
        read_table(bytes, "Clientes", &schema()).unwrap_err().kind,
        DecodeErrorKind::Guard(GuardError::InvalidZip)
    );
}

#[test]
fn rejects_concatenated_raw_deflate_inside_declared_stream() {
    let bytes = include_bytes!("fixtures/physical/concatenated.xlsx");
    assert_eq!(inspect(bytes), Err(GuardError::InvalidZip));
    assert_eq!(
        read_table(bytes, "Clientes", &schema()).unwrap_err().kind,
        DecodeErrorKind::Guard(GuardError::InvalidZip)
    );
}

#[test]
fn rejects_truncated_raw_deflate_even_with_consistent_zip_headers() {
    let bytes = include_bytes!("fixtures/physical/truncated.xlsx");
    assert_eq!(inspect(bytes), Err(GuardError::InvalidZip));
    assert_eq!(
        read_table(bytes, "Clientes", &schema()).unwrap_err().kind,
        DecodeErrorKind::Guard(GuardError::InvalidZip)
    );
}

fn verify_writer(bytes: &[u8], rows: usize) {
    let stats = inspect(bytes).unwrap();
    assert_eq!(stats.sheets, 2);
    let table = read_table(bytes, "Clientes", &schema()).unwrap();
    assert_eq!(table.len(), rows);
    for index in 0..rows {
        let i = index + 1;
        assert_eq!(table.sheet_row(index), Some(i + 1));
        assert_eq!(table.cell(index, 0), Some(&Scalar::Text(format!("{i:05}"))));
        assert_eq!(
            table.cell(index, 1),
            Some(&Scalar::Text("João & Ana".to_owned()))
        );
        assert_eq!(
            table.cell(index, 2),
            Some(&Scalar::Int(20 + (i % 70) as i64))
        );
        assert_eq!(
            table.cell(index, 3),
            Some(&Scalar::Bool(!i.is_multiple_of(2)))
        );
    }
    assert_eq!(table.sheet_row(rows), None);
}

#[test]
fn independent_writer_one_row() {
    verify_writer(include_bytes!("fixtures/physical/writer_1.xlsx"), 1);
}

#[test]
fn independent_writer_one_hundred_rows() {
    verify_writer(include_bytes!("fixtures/physical/writer_100.xlsx"), 100);
}

#[test]
fn independent_writer_one_thousand_rows() {
    verify_writer(include_bytes!("fixtures/physical/writer_1000.xlsx"), 1000);
}

#[test]
fn independent_writer_at_row_boundary() {
    verify_writer(
        include_bytes!("fixtures/physical/writer_10000.xlsx"),
        10_000,
    );
}
