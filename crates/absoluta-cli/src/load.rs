use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

const MAX_SOURCE_BYTES: usize = 1024 * 1024;

#[derive(Debug)]
pub enum LoadError {
    InvalidExtension,
    Io(io::Error),
    TooLarge,
}

pub fn load_source(path: &Path) -> Result<Vec<u8>, LoadError> {
    if path.extension() != Some(OsStr::new("abs")) {
        return Err(LoadError::InvalidExtension);
    }

    let file = File::open(path).map_err(LoadError::Io)?;

    read_bounded(file)
}

fn read_bounded(reader: impl Read) -> Result<Vec<u8>, LoadError> {
    let mut bytes = Vec::new();

    reader
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(LoadError::Io)?;

    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(LoadError::TooLarge);
    }

    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn reads_hello_source() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/core/hello.abs");

        let bytes = load_source(&path).expect("source should load");

        let expected: &[u8] = include_bytes!("../../../examples/core/hello.abs");

        assert_eq!(bytes.as_slice(), expected);
    }

    #[test]
    fn rejects_invalid_extension() {
        let result = load_source(Path::new("Cargo.toml"));

        assert!(matches!(result, Err(LoadError::InvalidExtension)));
    }

    #[test]
    fn accepts_empty_source() {
        let result = read_bounded(Cursor::new(Vec::<u8>::new()));

        assert!(result.expect("source should load").is_empty());
    }

    #[test]
    fn accepts_source_at_size_limit() {
        let data = vec![b'a'; MAX_SOURCE_BYTES];

        let result = read_bounded(Cursor::new(data));

        assert_eq!(result.expect("source should load").len(), MAX_SOURCE_BYTES);
    }

    #[test]
    fn rejects_source_above_size_limit() {
        let data = vec![b'a'; MAX_SOURCE_BYTES + 1];

        let result = read_bounded(Cursor::new(data));

        assert!(matches!(result, Err(LoadError::TooLarge)));
    }
}
