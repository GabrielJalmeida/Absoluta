pub const MAX_SOURCE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileId(u32);

impl FileId {
    pub fn new(id: u32) -> Self {
        Self(id)
    }
}

#[derive(Debug)]
pub enum SourceError {
    InvalidUtf8,
    TooLarge,
}

#[derive(Debug)]
pub struct SourceFile {
    id: FileId,
    name: String,
    text: String,
}

impl SourceFile {
    pub fn from_bytes(id: FileId, name: String, bytes: Vec<u8>) -> Result<Self, SourceError> {
        if bytes.len() > MAX_SOURCE_BYTES {
            return Err(SourceError::TooLarge);
        }

        let text = String::from_utf8(bytes).map_err(|_| SourceError::InvalidUtf8)?;

        Ok(Self { id, name, text })
    }

    pub fn id(&self) -> FileId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len_bytes(&self) -> usize {
        self.text.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    file_id: FileId,
    start_byte: usize,
    end_byte: usize,
}

impl Span {
    pub fn file_id(&self) -> FileId {
        self.file_id
    }

    pub fn start_byte(&self) -> usize {
        self.start_byte
    }

    pub fn end_byte(&self) -> usize {
        self.end_byte
    }
}

impl SourceFile {
    pub fn span(&self, start_byte: usize, end_byte: usize) -> Option<Span> {
        self.text.get(start_byte..end_byte)?;

        Some(Span {
            file_id: self.id,
            start_byte,
            end_byte,
        })
    }

    pub fn slice(&self, span: Span) -> Option<&str> {
        if span.file_id != self.id {
            return None;
        }

        self.text.get(span.start_byte..span.end_byte)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl SourceFile {
    pub fn position(&self, byte_offset: usize) -> Option<Position> {
        let prefix = self.text.get(..byte_offset)?;

        let mut line = 1;
        let mut column = 1;

        for (offset, character) in prefix.char_indices() {
            match character {
                '\u{feff}' if offset == 0 => {}

                '\r' if self.text.as_bytes().get(offset + 1) == Some(&b'\n') => {}

                '\n' => {
                    line += 1;
                    column = 1;
                }

                _ => {
                    column += 1;
                }
            }
        }

        Some(Position { line, column })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_source(id: u32, text: &str) -> SourceFile {
        SourceFile::from_bytes(
            FileId::new(id),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .expect("source should be valid")
    }

    #[test]
    fn preserves_source_content() {
        let text = "\u{feff}nome = \"João\"\r\nshow nome\r\n";
        let source = create_source(1, text);

        assert_eq!(source.text(), text);
        assert_eq!(source.len_bytes(), text.len());
        assert_eq!(source.id(), FileId::new(1));
        assert_eq!(source.name(), "test.abs");
    }

    #[test]
    fn rejects_invalid_utf8() {
        let result =
            SourceFile::from_bytes(FileId::new(1), "test.abs".to_string(), vec![0xFF, 0xFE]);

        assert!(matches!(result, Err(SourceError::InvalidUtf8)));
    }

    #[test]
    fn rejects_oversized_source() {
        let result = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            vec![b'a'; MAX_SOURCE_BYTES + 1],
        );

        assert!(matches!(result, Err(SourceError::TooLarge)));
    }

    #[test]
    fn extracts_valid_span() {
        let source = create_source(1, "aç😊");
        let span = source.span(1, 3).expect("valid span");

        assert_eq!(span.file_id(), FileId::new(1));
        assert_eq!(span.start_byte(), 1);
        assert_eq!(span.end_byte(), 3);
        assert_eq!(source.slice(span), Some("ç"));
    }

    #[test]
    fn rejects_invalid_span() {
        let source = create_source(1, "aç😊");

        assert!(source.span(2, 3).is_none());
        assert!(source.span(0, 8).is_none());
        assert!(source.span(3, 1).is_none());
    }

    #[test]
    fn accepts_empty_span_at_eof() {
        let source = create_source(1, "aç😊");
        let span = source.span(7, 7).expect("valid EOF span");

        assert_eq!(source.slice(span), Some(""));
    }

    #[test]
    fn rejects_span_from_another_file() {
        let first = create_source(1, "abc");
        let second = create_source(2, "xyz");

        let span = first.span(0, 2).expect("valid span");

        assert!(second.slice(span).is_none());
    }

    #[test]
    fn calculates_line_and_column() {
        let source = create_source(1, "abc\nxyz");

        assert_eq!(source.position(4), Some(Position { line: 2, column: 1 }));

        assert_eq!(source.position(7), Some(Position { line: 2, column: 4 }));
    }

    #[test]
    fn calculates_unicode_columns() {
        let source = create_source(1, "aç😊");

        assert_eq!(source.position(3), Some(Position { line: 1, column: 3 }));

        assert_eq!(source.position(7), Some(Position { line: 1, column: 4 }));
    }

    #[test]
    fn handles_crlf() {
        let source = create_source(1, "a\r\nb");

        assert_eq!(source.position(2), Some(Position { line: 1, column: 2 }));

        assert_eq!(source.position(3), Some(Position { line: 2, column: 1 }));
    }

    #[test]
    fn ignores_initial_bom_in_columns() {
        let source = create_source(1, "\u{feff}a");

        assert_eq!(source.position(3), Some(Position { line: 1, column: 1 }));
    }

    #[test]
    fn rejects_invalid_position() {
        let source = create_source(1, "aç");

        assert!(source.position(2).is_none());
        assert!(source.position(4).is_none());
    }
}
