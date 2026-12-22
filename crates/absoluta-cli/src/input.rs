use absoluta_core::InputError;
use std::io::BufRead;

/// Consume one line, without materializing unbounded stdin. Keep at most
/// max_bytes payload bytes plus a possible trailing CR pending an LF.
/// On failure the program stops; do not drain an arbitrarily long line.
pub(crate) fn read_bounded_line(
    reader: &mut impl BufRead,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, InputError> {
    let mut line = Vec::new();
    loop {
        let available = reader.fill_buf().map_err(|_| InputError::Io)?;
        if available.is_empty() {
            return if line.is_empty() {
                Ok(None)
            } else if line.len() > max_bytes {
                Err(InputError::TooLarge)
            } else {
                Ok(Some(line))
            };
        }

        let newline = available.iter().position(|byte| *byte == b'\n');
        let chunk = &available[..newline.unwrap_or(available.len())];
        let length = line
            .len()
            .checked_add(chunk.len())
            .ok_or(InputError::TooLarge)?;
        let possible_cr = chunk.last().or_else(|| line.last()) == Some(&b'\r');
        if length > max_bytes && !(length - 1 == max_bytes && possible_cr) {
            return Err(InputError::TooLarge);
        }

        line.try_reserve_exact(chunk.len())
            .map_err(|_| InputError::TooLarge)?;
        line.extend_from_slice(chunk);
        let consumed = chunk.len() + usize::from(newline.is_some());
        reader.consume(consumed);

        if newline.is_some() {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Some(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Cursor, Read};

    #[test]
    fn reads_lf_crlf_empty_and_final_unterminated_lines() {
        let mut reader = BufReader::with_capacity(2, Cursor::new(b"a\r\n\nabc\nlast"));
        for expected in [
            b"a".as_slice(),
            b"".as_slice(),
            b"abc".as_slice(),
            b"last".as_slice(),
        ] {
            assert_eq!(
                read_bounded_line(&mut reader, 4).unwrap().unwrap(),
                expected
            );
        }
        assert_eq!(read_bounded_line(&mut reader, 4).unwrap(), None);
    }

    #[test]
    fn handles_exact_byte_limit_and_potential_cr_across_chunks() {
        let mut reader = BufReader::with_capacity(2, Cursor::new(b"abc\r\nabc\n"));
        assert_eq!(
            read_bounded_line(&mut reader, 3).unwrap(),
            Some(b"abc".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 3).unwrap(),
            Some(b"abc".to_vec())
        );
        let mut reader = BufReader::with_capacity(1, Cursor::new(b"\r\n"));
        assert_eq!(read_bounded_line(&mut reader, 0).unwrap(), Some(Vec::new()));
    }

    #[test]
    fn rejects_overlong_input_without_draining_and_checks_unterminated_cr() {
        let buffer = vec![b'x'; 100_000];
        let mut reader = BufReader::with_capacity(2, Cursor::new(buffer));
        assert_eq!(read_bounded_line(&mut reader, 3), Err(InputError::TooLarge));
        assert!(reader.get_ref().position() < 10);
        let mut reader = Cursor::new(b"abc\r");
        assert_eq!(read_bounded_line(&mut reader, 3), Err(InputError::TooLarge));
        let mut reader = Cursor::new(b"abcd\n");
        assert_eq!(read_bounded_line(&mut reader, 3), Err(InputError::TooLarge));
    }

    #[test]
    fn preserves_raw_bytes_for_core_utf8_validation_and_reports_io_failure() {
        let mut reader = Cursor::new([0xff, b'\n']);
        assert_eq!(read_bounded_line(&mut reader, 1).unwrap(), Some(vec![0xff]));

        struct Failing;
        impl Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("simulated error"))
            }
        }
        let mut reader = BufReader::new(Failing);
        assert_eq!(read_bounded_line(&mut reader, 10), Err(InputError::Io));
    }
}
