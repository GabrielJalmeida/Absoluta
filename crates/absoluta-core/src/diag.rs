use crate::source::{SourceError, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    InvalidArgument,
    SourceUnavailable,
    InvalidUtf8,
    SourceTooLarge,
    InvalidCharacter,
    InternalError,
    UnterminatedString,
    TokenLimit,
    InvalidIndentation,
    UnexpectedSyntax,
    UndefinedName,
    NameConflict,
    InvalidSignature,
    TypeMismatch,
    ArithmeticOverflow,
    DivisionByZero,
    RuntimeLimit,
    IndexOutOfBounds,
    InvalidInput,
    EndOfInput,
    InputUnavailable,
    FileOperationFailed,
    FileOutcomeUnknown,
    AiOperationFailed,
    UnsupportedFeature,
    CapabilityDenied,
    InvalidPolicy,
    DryRunIncomplete,
}

impl DiagnosticCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidArgument => "ABS-CLI-001",
            Self::SourceUnavailable => "ABS-SRC-001",
            Self::InvalidUtf8 => "ABS-SRC-002",
            Self::SourceTooLarge => "ABS-SRC-003",
            Self::InvalidCharacter => "ABS-LEX-002",
            Self::InternalError => "ABS-INT-001",
            Self::UnterminatedString => "ABS-LEX-001",
            Self::TokenLimit => "ABS-LEX-003",
            Self::InvalidIndentation => "ABS-LEX-004",
            Self::UnexpectedSyntax => "ABS-PAR-001",
            Self::UndefinedName => "ABS-NAME-001",
            Self::NameConflict => "ABS-NAME-002",
            Self::InvalidSignature => "ABS-TYPE-004",
            Self::TypeMismatch => "ABS-TYPE-001",
            Self::ArithmeticOverflow => "ABS-RUN-001",
            Self::DivisionByZero => "ABS-RUN-002",
            Self::RuntimeLimit => "ABS-RUN-003",
            Self::IndexOutOfBounds => "ABS-RUN-004",
            Self::InvalidInput => "ABS-RUN-005",
            Self::EndOfInput => "ABS-RUN-006",
            Self::InputUnavailable => "ABS-RUN-007",
            Self::FileOperationFailed => "ABS-RUN-008",
            Self::FileOutcomeUnknown => "ABS-RUN-009",
            Self::AiOperationFailed => "ABS-RUN-010",
            Self::UnsupportedFeature => "ABS-SEM-001",
            Self::CapabilityDenied => "ABS-CAP-001",
            Self::InvalidPolicy => "ABS-CAP-004",
            Self::DryRunIncomplete => "ABS-DRY-001",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
        }
    }
}

#[derive(Debug)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub message: String,
    pub primary_span: Option<Span>,
}

impl Diagnostic {
    pub fn error(
        code: DiagnosticCode,
        message: impl Into<String>,
        primary_span: Option<Span>,
    ) -> Self {
        Self {
            code,
            severity: Severity::Error,
            message: message.into(),
            primary_span,
        }
    }
}

impl From<SourceError> for Diagnostic {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::InvalidUtf8 => {
                Self::error(DiagnosticCode::InvalidUtf8, "invalid UTF-8", None)
            }

            SourceError::TooLarge => {
                Self::error(DiagnosticCode::SourceTooLarge, "source too large", None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_invalid_utf8_error() {
        let diagnostic = Diagnostic::from(SourceError::InvalidUtf8);

        assert_eq!(diagnostic.code, DiagnosticCode::InvalidUtf8);
        assert_eq!(diagnostic.code.as_str(), "ABS-SRC-002");
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.message, "invalid UTF-8");
        assert!(diagnostic.primary_span.is_none());
    }

    #[test]
    fn converts_source_limit_error() {
        let diagnostic = Diagnostic::from(SourceError::TooLarge);

        assert_eq!(diagnostic.code.as_str(), "ABS-SRC-003");
        assert_eq!(diagnostic.message, "source too large");
    }

    #[test]
    fn preserves_stable_diagnostic_codes() {
        assert_eq!(DiagnosticCode::InvalidArgument.as_str(), "ABS-CLI-001");

        assert_eq!(DiagnosticCode::SourceUnavailable.as_str(), "ABS-SRC-001");
        assert_eq!(DiagnosticCode::InvalidIndentation.as_str(), "ABS-LEX-004");
        assert_eq!(DiagnosticCode::IndexOutOfBounds.as_str(), "ABS-RUN-004");
        assert_eq!(DiagnosticCode::InvalidInput.as_str(), "ABS-RUN-005");
        assert_eq!(DiagnosticCode::EndOfInput.as_str(), "ABS-RUN-006");
        assert_eq!(DiagnosticCode::InputUnavailable.as_str(), "ABS-RUN-007");
        assert_eq!(DiagnosticCode::UnsupportedFeature.as_str(), "ABS-SEM-001");
        assert_eq!(DiagnosticCode::CapabilityDenied.as_str(), "ABS-CAP-001");
        assert_eq!(DiagnosticCode::InvalidPolicy.as_str(), "ABS-CAP-004");
    }
}
