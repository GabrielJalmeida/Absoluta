use absoluta_core::{Diagnostic, DiagnosticCode, Requirement, SourceFile};
use serde_json::{Value, json};

const SCHEMA_VERSION: u32 = 1;

fn diagnostic_json(diagnostic: &Diagnostic, file: &str, source: Option<&SourceFile>) -> Value {
    let span = diagnostic.primary_span.filter(|span| {
        source.is_some_and(|source| source.id() == span.file_id() && source.slice(*span).is_some())
    });

    let position = span.and_then(|span| source?.position(span.start_byte()));

    json!({
        "code": diagnostic.code.as_str(),
        "severity": diagnostic.severity.as_str(),
        "message": diagnostic.message.as_str(),
        "file": file,
        "span": span.map(|span| {
            json!({
                "start_byte": span.start_byte(),
                "end_byte": span.end_byte()
            })
        }),
        "line": position.as_ref().map(|position| position.line),
        "column": position.as_ref().map(|position| position.column),
        "notes": [],
        "help": null
    })
}

fn requirement_json(requirement: &Requirement, source: Option<&SourceFile>) -> Value {
    let span = requirement.origin;
    let origin = source
        .filter(|source| source.id() == span.file_id() && source.slice(span).is_some())
        .map(|source| {
            let position = source.position(span.start_byte());
            json!({
                "start_byte": span.start_byte(),
                "end_byte": span.end_byte(),
                "line": position.as_ref().map(|position| position.line),
                "column": position.as_ref().map(|position| position.column)
            })
        });

    json!({
        "kind": requirement.kind(),
        "target": requirement.target.as_str(),
        "target_kind": "known",
        "condition": requirement.condition.as_str(),
        "origin": origin
    })
}

pub fn check_report(
    file: &str,
    source: Option<&SourceFile>,
    diagnostics: &[Diagnostic],
    truncated: bool,
    requirements: &[Requirement],
) -> Value {
    let complete_requirements = !truncated
        && diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code == DiagnosticCode::CapabilityDenied);
    let diagnostics: Vec<Value> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic_json(diagnostic, file, source))
        .collect();

    // A policy denial comes after successful, complete static analysis;
    // do not discard the requirements the user needs to inspect. Other
    // failures must not claim a complete analysis.
    let requirements: Vec<Value> = if complete_requirements {
        requirements
            .iter()
            .map(|requirement| requirement_json(requirement, source))
            .collect()
    } else {
        Vec::new()
    };

    json!({
        "schema_version": SCHEMA_VERSION,
        "file": file,
        "ok": diagnostics.is_empty() && !truncated,
        "diagnostics": diagnostics,
        "requirements": requirements,
        "truncated": truncated
    })
}

pub fn run_diagnostic(
    file: &str,
    source: Option<&SourceFile>,
    diagnostic: &Diagnostic,
    truncated: bool,
) -> Value {
    let mut value = diagnostic_json(diagnostic, file, source);

    value["schema_version"] = json!(SCHEMA_VERSION);
    value["truncated"] = json!(truncated);

    value
}

pub fn human_message(message: &str) -> String {
    let mut result = String::new();

    for character in message.chars() {
        if character.is_control()
            || matches!(
                character,
                '\u{061c}'
                    | '\u{200e}'
                    | '\u{200f}'
                    | '\u{2028}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}'
            )
        {
            result.extend(character.escape_default());
        } else {
            result.push(character);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_dangerous_terminal_controls() {
        assert_eq!(human_message("ação\n\u{001b}[31m"), r"ação\n\u{1b}[31m");

        assert_eq!(human_message("abc\u{202e}def"), r"abc\u{202e}def");

        assert_eq!(human_message("Olá, Gabriel!"), "Olá, Gabriel!");
    }
}
