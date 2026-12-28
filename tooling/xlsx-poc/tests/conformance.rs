use absoluta_xlsx_poc::{GuardError as E, inspect};

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("fixtures/", $name, ".xlsx"))
    };
}

macro_rules! rejects {
    ($test:ident, $file:literal, $code:expr) => {
        #[test]
        fn $test() {
            assert_eq!(inspect(fixture!($file)), Err($code));
        }
    };
}

#[test]
fn reads_two_sheets_without_returning_cells() {
    let stats = inspect(fixture!("openpyxl")).unwrap();
    assert_eq!(stats.sheets, 2);
    assert_eq!(stats.parts, 10);
    assert!(stats.expanded_bytes < 64 * 1024);
    assert!(stats.xml_events > 0);
}

#[test]
fn stored_and_deflate_produce_same_inspection() {
    assert_eq!(
        inspect(fixture!("stored")).unwrap(),
        inspect(fixture!("openpyxl")).unwrap()
    );
}

rejects!(
    refuses_formula_in_another_sheet_even_with_cache,
    "formula_other_sheet",
    E::Formula
);
rejects!(refuses_unknown_part, "unknown_part", E::UnsupportedPart);
rejects!(refuses_macro, "macro_part", E::UnsupportedPart);
rejects!(
    refuses_duplicate_zip_part,
    "duplicate_part",
    E::DuplicatePart
);
rejects!(refuses_traversal_part, "traversal_part", E::UnsupportedPart);
rejects!(requires_workbook, "missing_workbook", E::MissingPart);
rejects!(
    refuses_external_relationship,
    "external_link",
    E::InvalidRelationship
);
rejects!(
    refuses_missing_target,
    "missing_target",
    E::InvalidRelationship
);
rejects!(
    refuses_duplicate_relationship,
    "duplicate_link",
    E::InvalidRelationship
);
rejects!(
    refuses_wrong_relationship_type,
    "wrong_relationship_type",
    E::InvalidRelationship
);
rejects!(
    refuses_unbound_sheet,
    "unbound_sheet",
    E::InvalidRelationship
);
rejects!(
    refuses_wrong_content_type,
    "wrong_manifest",
    E::InvalidManifest
);
rejects!(
    refuses_missing_override,
    "missing_override",
    E::InvalidManifest
);
rejects!(refuses_dtd, "doctype", E::UnsupportedXml);
rejects!(refuses_unknown_entity, "unknown_reference", E::InvalidXml);
rejects!(refuses_invalid_utf8, "invalid_utf8", E::InvalidXml);
rejects!(refuses_unclosed_xml, "unclosed_xml", E::InvalidXml);
rejects!(refuses_multiple_roots, "two_roots", E::InvalidXml);
rejects!(refuses_duplicate_attribute, "duplicate_attr", E::InvalidXml);
rejects!(refuses_excessive_xml_depth, "deep_xml", E::XmlDepth);
rejects!(refuses_other_encoding, "non_utf8_decl", E::UnsupportedXml);
rejects!(
    refuses_processing_instruction,
    "unexpected_pi",
    E::UnsupportedXml
);
rejects!(refuses_trailing_bytes, "trailing", E::UnsupportedZip);
rejects!(refuses_encrypted_flag, "encrypted_flag", E::UnsupportedZip);
rejects!(refuses_bad_crc, "crc_wrong", E::InvalidZip);
rejects!(
    refuses_understated_expansion,
    "size_understated",
    E::InvalidZip
);
rejects!(
    refuses_local_metadata_mismatch,
    "local_mismatch",
    E::InvalidZip
);
rejects!(refuses_symlink_mode, "symlink_mode", E::UnsupportedZip);
rejects!(refuses_duplicate_eocd, "duplicate_eof", E::InvalidZip);

#[test]
fn malformed_input_never_returns_payload() {
    for len in 0..22 {
        assert!(inspect(&[0_u8; 22][..len]).is_err());
    }
    let error = inspect(fixture!("external_link")).unwrap_err().to_string();
    assert_eq!(error, "InvalidRelationship");
}

#[test]
fn rejects_truncated_fixture_at_every_prefix() {
    // Bounded, deterministic corpus: the input is a single tiny synthetic ZIP.
    let bytes = fixture!("openpyxl");
    for end in 0..bytes.len() {
        assert!(inspect(&bytes[..end]).is_err(), "prefix length {end}");
    }
}
