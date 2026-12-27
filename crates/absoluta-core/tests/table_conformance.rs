use absoluta_core::ScalarType::{Bool, Float, Int, Text};
use absoluta_core::table::*;
use absoluta_core::{FiniteFloat, ScalarType};

fn schema(fields: &[(&str, ScalarType)]) -> Schema {
    Schema::new(
        fields
            .iter()
            .map(|(name, kind)| ColumnSpec {
                name: (*name).to_owned(),
                kind: *kind,
            })
            .collect(),
    )
    .unwrap()
}

fn one(kind: ScalarType) -> Schema {
    schema(&[("x", kind)])
}

fn err(bytes: &[u8], schema: Schema, expected: ErrorKind) {
    assert_eq!(
        read_csv(bytes, schema, Separator::default())
            .unwrap_err()
            .kind,
        expected
    );
}

#[test]
fn comma_default_and_semicolon_explicit() {
    let fields = [("id", Text), ("idade", Int), ("ativo", Bool)];
    let comma = read_csv(
        b"id,idade,ativo\n00042,22,true",
        schema(&fields),
        Separator::default(),
    )
    .unwrap();
    let semi = read_csv(
        b"id;idade;ativo\n00042;22;true",
        schema(&fields),
        Separator::new(";").unwrap(),
    )
    .unwrap();
    assert_eq!(comma.cell(0, 0), Some(Cell::Text("00042")));
    assert_eq!(comma.cell(0, 1), Some(Cell::Int(22)));
    assert_eq!(comma.cell(0, 2), Some(Cell::Bool(true)));
    assert_eq!(comma, semi);
    assert_eq!(
        save_csv(&semi, Separator::new(";").unwrap()).unwrap(),
        b"id;idade;ativo\n00042;22;true\n"
    );
}

#[test]
fn invalid_separators_and_no_sniffing() {
    for bad in ["", ";;", "é", "\n", "\r", "\"", "x", " "] {
        assert_eq!(
            Separator::new(bad).unwrap_err().kind,
            ErrorKind::InvalidSeparator
        );
    }
    assert!(Separator::new("\t").is_ok());
    assert!(Separator::new("|").is_ok());
    err(
        b"x;y\n1;2\n",
        schema(&[("x", Int), ("y", Int)]),
        ErrorKind::InvalidWidth,
    );
}

#[test]
fn validates_schema_before_content() {
    assert_eq!(
        Schema::new(vec![]).unwrap_err().kind,
        ErrorKind::InvalidSchema
    );
    for bad in ["", "1id", "a b", "a-b", "nome,idade"] {
        assert_eq!(
            Schema::new(vec![ColumnSpec {
                name: bad.into(),
                kind: Text
            }])
            .unwrap_err()
            .kind,
            ErrorKind::InvalidSchema
        );
    }
    let dup = || ColumnSpec {
        name: "id".into(),
        kind: Text,
    };
    assert_eq!(
        Schema::new(vec![dup(), dup()]).unwrap_err().kind,
        ErrorKind::DuplicateColumn
    );
    let many = (0..=MAX_COLUMNS)
        .map(|i| ColumnSpec {
            name: format!("col{i}"),
            kind: Text,
        })
        .collect();
    assert_eq!(Schema::new(many).unwrap_err().kind, ErrorKind::ColumnLimit);
}

#[test]
fn preserves_bom_unicode_crlf_and_record_origins() {
    let data = "\u{feff}id,nome\r\n00042,\"Ana, \"\"Maria\"\"\r\nJoão\"\r\n00043,NA";
    let table = read_csv(
        data.as_bytes(),
        schema(&[("id", Text), ("nome", Text)]),
        Separator::default(),
    )
    .unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table.cell(0, 1), Some(Cell::Text("Ana, \"Maria\"\r\nJoão")));
    assert_eq!(table.cell(1, 1), Some(Cell::Text("NA")));
    assert_eq!(
        table.origin(0),
        Some(Origin {
            record: 2,
            line: 2,
            byte: 12
        })
    );
    assert_eq!(
        table.origin(1),
        Some(Origin {
            record: 3,
            line: 4,
            byte: data.find("00043").unwrap()
        })
    );
    assert_eq!(table.origin(2), None);
    let serialized = save_csv(&table, Separator::default()).unwrap();
    let reread = read_csv(
        &serialized,
        schema(&[("id", Text), ("nome", Text)]),
        Separator::default(),
    )
    .unwrap();
    for row in 0..2 {
        for column in 0..2 {
            assert_eq!(reread.cell(row, column), table.cell(row, column));
        }
    }
}

#[test]
fn strict_header_requires_exact_names_width_and_order() {
    let fields = [("id", Text), ("nome", Text)];
    for input in [
        b"id,id\na,b".as_slice(),
        b"nome,id\na,b",
        b"ID,nome\na,b",
        b"id, nome\na,b",
    ] {
        err(input, schema(&fields), ErrorKind::HeaderMismatch);
    }
    err(b"id\na", schema(&fields), ErrorKind::InvalidWidth);
    err(
        b"id,nome,extra\na,b,c",
        schema(&fields),
        ErrorKind::InvalidWidth,
    );
    err(b"", one(Text), ErrorKind::MissingHeader);
    err(
        b"\xef\xbb\xbf\xef\xbb\xbfx\na",
        one(Text),
        ErrorKind::HeaderMismatch,
    );
}

#[test]
fn header_only_is_a_valid_empty_table() {
    for input in [b"x".as_slice(), b"x\n", b"x\r\n"] {
        let table = read_csv(input, one(Text), Separator::default()).unwrap();
        assert!(table.is_empty());
        assert_eq!(save_csv(&table, Separator::default()).unwrap(), b"x\n");
    }
}

#[test]
fn strict_quotes_reject_non_csv_dialects() {
    for input in [
        b"x\n\"abc".as_slice(),
        b"x\na\"b",
        b"x\n\"a\"b",
        b"x\n\"a\" ",
        b"x\n \"a\"",
    ] {
        err(input, one(Text), ErrorKind::MalformedQuote);
    }
    err(b"x\nabc\rdef", one(Text), ErrorKind::InvalidNewline);
    err(b"x\n\"abc\rdef\"", one(Text), ErrorKind::InvalidNewline);
    err(b"x\n\xff", one(Text), ErrorKind::InvalidUtf8);
    err(b"x\n\n", one(Text), ErrorKind::EmptyRecord);
    err(b"x\r\n\r\n", one(Text), ErrorKind::EmptyRecord);
}

#[test]
fn blank_text_is_distinct_from_a_missing_field() {
    let table = read_csv(
        b"x,y\n,\nNA,\"\"",
        schema(&[("x", Text), ("y", Text)]),
        Separator::default(),
    )
    .unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table.cell(0, 0), Some(Cell::Text("")));
    assert_eq!(table.cell(0, 1), Some(Cell::Text("")));
    assert_eq!(table.cell(1, 0), Some(Cell::Text("NA")));
    let single = read_csv(b"x\n\"\"", one(Text), Separator::default()).unwrap();
    let bytes = save_csv(&single, Separator::default()).unwrap();
    let roundtrip = read_csv(&bytes, one(Text), Separator::default()).unwrap();
    assert_eq!(roundtrip.cell(0, 0), Some(Cell::Text("")));
    err(
        b"x,y\n1",
        schema(&[("x", Text), ("y", Text)]),
        ErrorKind::InvalidWidth,
    );
    err(
        b"x,y\n1,2,3",
        schema(&[("x", Text), ("y", Text)]),
        ErrorKind::InvalidWidth,
    );
}

#[test]
fn typed_values_no_guessing_or_whitespace_coercion() {
    let fields = [("a", Int), ("b", Float), ("c", Bool), ("d", Text)];
    let table = read_csv(
        b"a,b,c,d\n-9223372036854775808,2.5,false,  NA  \n9223372036854775807,-0.0,true,00042",
        schema(&fields),
        Separator::default(),
    )
    .unwrap();
    assert_eq!(table.cell(0, 0), Some(Cell::Int(i64::MIN)));
    assert_eq!(table.cell(1, 0), Some(Cell::Int(i64::MAX)));
    assert_eq!(
        table.cell(0, 1),
        Some(Cell::Float(FiniteFloat::new(2.5).unwrap()))
    );
    assert_eq!(
        table.cell(1, 1),
        Some(Cell::Float(FiniteFloat::new(0.0).unwrap()))
    );
    assert_eq!(table.cell(1, 2), Some(Cell::Bool(true)));
    assert_eq!(table.cell(0, 3), Some(Cell::Text("  NA  ")));
    assert_eq!(table.cell(1, 3), Some(Cell::Text("00042")));
    for (kind, cases) in [
        (
            Int,
            &[
                "\"\"",
                "9223372036854775808",
                "-9223372036854775809",
                "1.0",
                " 1",
                "1e3",
                "NA",
            ][..],
        ),
        (
            Float,
            &["\"\"", "NaN", "inf", "1e3", " 1.5", ".5", "1.", "\"1,25\""][..],
        ),
        (Bool, &["\"\"", "TRUE", "1", " true", "false "][..]),
    ] {
        for value in cases {
            err(
                format!("x\n{value}").as_bytes(),
                one(kind),
                ErrorKind::InvalidCell,
            );
        }
    }
    let huge = format!("x\n{}", "9".repeat(400));
    err(huge.as_bytes(), one(Float), ErrorKind::InvalidCell);
}

#[test]
fn malformed_last_record_reports_origin_without_payload() {
    let bad = b"x\n42\nsecret_invalid";
    let error = read_csv(bad, one(Int), Separator::default()).unwrap_err();
    assert_eq!(error.kind, ErrorKind::InvalidCell);
    assert_eq!(
        error.origin,
        Some(Origin {
            record: 3,
            line: 3,
            byte: 5
        })
    );
    assert_eq!(error.column, Some(1));
    assert!(!error.to_string().contains("secret_invalid"));
}

#[test]
fn no_terminal_escape_sequences_in_cells() {
    for invalid in ["x\nsecret\u{001b}[31m", "x\nsecret\0", "x\nsecret\u{202e}"] {
        err(invalid.as_bytes(), one(Text), ErrorKind::InvalidControl);
    }
}

#[test]
fn filtering_preserves_types_original_and_provenance() {
    let fields = [("id", Text), ("ativo", Bool)];
    let table = read_csv(
        b"id,ativo\na,true\nb,false\nc,true",
        schema(&fields),
        Separator::default(),
    )
    .unwrap();
    let filtered = table.filter_eq("ativo", Cell::Bool(true)).unwrap();
    assert_eq!(table.len(), 3);
    assert_eq!(filtered.len(), 2);
    assert_eq!(filtered.schema(), table.schema());
    assert_eq!(filtered.cell(1, 0), Some(Cell::Text("c")));
    assert_eq!(filtered.origin(1), table.origin(2));
    assert_eq!(
        table
            .filter_eq("missing", Cell::Bool(false))
            .unwrap_err()
            .kind,
        ErrorKind::UnknownColumn
    );
    assert_eq!(
        table
            .filter_eq("ativo", Cell::Text("true"))
            .unwrap_err()
            .kind,
        ErrorKind::IncompatibleType
    );
    assert!(
        table
            .filter_eq("id", Cell::Text("unknown"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        save_csv(&filtered, Separator::default()).unwrap(),
        b"id,ativo\na,true\nc,true\n"
    );
}

#[test]
fn spreadsheet_formula_risks_rejected_before_output_is_returned() {
    for text in [
        "=1+2",
        "+1",
        "-2",
        "@A1",
        "   =1",
        "\tplain",
        "\u{feff}=1",
        "＋1",
    ] {
        let input = format!("x\nnormal\n\"{text}\"");
        let table = read_csv(input.as_bytes(), one(Text), Separator::default()).unwrap();
        let error = save_csv(&table, Separator::default()).unwrap_err();
        assert_eq!(error.kind, ErrorKind::FormulaRisk);
        assert_eq!(error.origin, table.origin(1));
    }
    let table = read_csv(b"x\n-2", one(Int), Separator::default()).unwrap();
    assert_eq!(save_csv(&table, Separator::default()).unwrap(), b"x\n-2\n");
}

#[test]
fn field_limit_counts_decoded_utf8_bytes_and_doubled_quotes() {
    let exact = format!("x\n{}", "é".repeat(MAX_FIELD_BYTES / 2));
    assert!(read_csv(exact.as_bytes(), one(Text), Separator::default()).is_ok());
    let excess = exact + "a";
    err(excess.as_bytes(), one(Text), ErrorKind::FieldLimit);
    let escaped = format!("x\n\"{}\"", "\"\"".repeat(MAX_FIELD_BYTES));
    let table = read_csv(escaped.as_bytes(), one(Text), Separator::default()).unwrap();
    let expected = "\"".repeat(MAX_FIELD_BYTES);
    assert_eq!(table.cell(0, 0), Some(Cell::Text(expected.as_str())));
}

#[test]
fn byte_row_and_cell_limits() {
    err(
        &vec![b'x'; MAX_INPUT_BYTES + 1],
        one(Text),
        ErrorKind::InputLimit,
    );
    let exact_rows = format!("x\n{}", "a\n".repeat(MAX_ROWS));
    let table = read_csv(exact_rows.as_bytes(), one(Text), Separator::default()).unwrap();
    assert_eq!(table.len(), MAX_ROWS);
    err(
        (exact_rows + "a\n").as_bytes(),
        one(Text),
        ErrorKind::RowLimit,
    );

    let names: Vec<String> = (0..MAX_COLUMNS).map(|i| format!("c{i}")).collect();
    let fields = || {
        Schema::new(
            names
                .iter()
                .map(|name| ColumnSpec {
                    name: name.clone(),
                    kind: Text,
                })
                .collect(),
        )
        .unwrap()
    };
    let header = names.join(",");
    let row = format!("{}\n", ",".repeat(MAX_COLUMNS - 1));
    let at_limit = format!("{header}\n{}", row.repeat(MAX_CELLS / MAX_COLUMNS));
    assert!(read_csv(at_limit.as_bytes(), fields(), Separator::default()).is_ok());
    err((at_limit + &row).as_bytes(), fields(), ErrorKind::CellLimit);
}

#[test]
fn bounded_output_refuses_even_one_byte_over() {
    let mut input = b"x\n".to_vec();
    while MAX_INPUT_BYTES - input.len() > MAX_FIELD_BYTES + 1 {
        input.extend(std::iter::repeat_n(b'a', MAX_FIELD_BYTES));
        input.push(b'\n');
    }
    input.resize(MAX_INPUT_BYTES, b'a');
    let table = read_csv(&input, one(Text), Separator::default()).unwrap();
    assert_eq!(
        save_csv(&table, Separator::default()).unwrap_err().kind,
        ErrorKind::OutputLimit
    );
}

/// Small deterministic corpus across delimiter, Unicode, quotes, spaces and
/// line endings. A successful save must reproduce every value and row order.
#[test]
fn deterministic_roundtrip_corpus() {
    let atoms = [
        "", "0", "NA", "a,b", "a;b", "José", "a\"b", "a\nb", "a\r\nb", "  a  ",
    ];
    let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    for separator in [",", ";", "|"] {
        let sep = Separator::new(separator).unwrap();
        for a in atoms {
            for b in atoms {
                let input = format!("x{separator}y\n{}{separator}{}", quote(a), quote(b));
                let fields = [("x", Text), ("y", Text)];
                let table = read_csv(input.as_bytes(), schema(&fields), sep).unwrap();
                assert_eq!(table.cell(0, 0), Some(Cell::Text(a)));
                assert_eq!(table.cell(0, 1), Some(Cell::Text(b)));
                let bytes = save_csv(&table, sep).unwrap();
                let again = read_csv(&bytes, schema(&fields), sep).unwrap();
                assert_eq!(again.cell(0, 0), Some(Cell::Text(a)));
                assert_eq!(again.cell(0, 1), Some(Cell::Text(b)));
            }
        }
    }
}
