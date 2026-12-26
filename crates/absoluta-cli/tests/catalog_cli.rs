use absoluta_core::{
    Builtin, DiagnosticCode, FileId, SourceFile, lower_program, parse_program, resolve_program,
};

#[test]
fn excludes_simulated_catalog_entry_from_production() {
    assert!(Builtin::lookup("rf06_probe").is_none());
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "simulation.abs".into(),
        b"rf06_probe(42, true)".to_vec(),
    )
    .unwrap();

    let program = parse_program(&source).unwrap();
    let error = resolve_program(lower_program(program)).unwrap_err();
    assert_eq!(error.code, DiagnosticCode::UndefinedName);
}
