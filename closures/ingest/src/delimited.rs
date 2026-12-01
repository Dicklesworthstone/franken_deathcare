//! Bounded RFC4180-style records for the native publisher adapters.

use crate::snapshot::SnapshotRefusal;

const MAX_FIELDS: usize = 32;
const MAX_FIELD_BYTES: usize = 4096;

fn invalid() -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, "invalid or oversized delimited source record")
}

/// One record at a time, so parsing does not duplicate an entire source file.
/// A terminal newline is optional. Empty records are returned, not discarded.
pub(crate) struct DelimitedReader<'a> {
    input: &'a [u8],
    separator: u8,
    position: usize,
}

impl<'a> DelimitedReader<'a> {
    pub(crate) fn new(
        input: &'a [u8],
        separator: u8,
        max_bytes: usize,
    ) -> Result<Self, SnapshotRefusal> {
        if input.is_empty() || input.len() > max_bytes || !matches!(separator, b',' | b'\t') {
            return Err(invalid());
        }
        let input = input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input);
        std::str::from_utf8(input).map_err(|_| invalid())?;
        if input.contains(&0) {
            return Err(invalid());
        }
        Ok(Self {
            input,
            separator,
            position: 0,
        })
    }

    pub(crate) fn next_record(&mut self) -> Result<Option<Vec<String>>, SnapshotRefusal> {
        if self.position == self.input.len() {
            return Ok(None);
        }
        let mut fields = Vec::new();
        loop {
            if fields.len() == MAX_FIELDS {
                return Err(invalid());
            }
            let mut field = Vec::new();
            if self.input.get(self.position) == Some(&b'"') {
                self.position += 1;
                loop {
                    let byte = *self.input.get(self.position).ok_or_else(invalid)?;
                    self.position += 1;
                    if byte == b'"' {
                        if self.input.get(self.position) == Some(&b'"') {
                            self.position += 1;
                            field.push(b'"');
                        } else {
                            break;
                        }
                    } else {
                        field.push(byte);
                    }
                    if field.len() > MAX_FIELD_BYTES {
                        return Err(invalid());
                    }
                }
            } else {
                while let Some(&byte) = self.input.get(self.position) {
                    if byte == self.separator || matches!(byte, b'\r' | b'\n') {
                        break;
                    }
                    if byte == b'"' {
                        return Err(invalid());
                    }
                    field.push(byte);
                    self.position += 1;
                    if field.len() > MAX_FIELD_BYTES {
                        return Err(invalid());
                    }
                }
            }
            fields.push(String::from_utf8(field).map_err(|_| invalid())?);
            match self.input.get(self.position).copied() {
                Some(byte) if byte == self.separator => self.position += 1,
                Some(b'\n') => {
                    self.position += 1;
                    return Ok(Some(fields));
                }
                Some(b'\r') if self.input.get(self.position + 1) == Some(&b'\n') => {
                    self.position += 2;
                    return Ok(Some(fields));
                }
                None => return Ok(Some(fields)),
                _ => return Err(invalid()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_csv_handles_bom_crlf_unicode_delimiters_and_escaped_quotes() {
        let mut reader = DelimitedReader::new(
            "\u{feff}\"a,b\",\"Qu\u{e9}bec\",\"say \"\"hello\"\"\"\r\n1,,3".as_bytes(),
            b',',
            1024,
        )
        .unwrap();
        assert_eq!(
            reader.next_record().unwrap().unwrap(),
            ["a,b", "Qu\u{e9}bec", "say \"hello\""]
        );
        assert_eq!(reader.next_record().unwrap().unwrap(), ["1", "", "3"]);
        assert!(reader.next_record().unwrap().is_none());
    }

    #[test]
    fn quoted_tsv_retains_notes_and_trailing_empty_fields() {
        let mut reader = DelimitedReader::new(b"\"a\tb\"\tc\t\n---\n", b'\t', 1024).unwrap();
        assert_eq!(reader.next_record().unwrap().unwrap(), ["a\tb", "c", ""]);
        assert_eq!(reader.next_record().unwrap().unwrap(), ["---"]);
        assert!(reader.next_record().unwrap().is_none());
    }

    #[test]
    fn malformed_quotes_and_bounded_records_fail_without_echoing_input() {
        for input in [
            b"\"secret\"suffix\n".as_slice(),
            b"\"unterminated",
            b"a\"b,c",
            b"a\rb",
        ] {
            let error = DelimitedReader::new(input, b',', 1024)
                .unwrap()
                .next_record()
                .unwrap_err();
            assert_eq!(error.code_num, 251);
            assert!(!error.detail.contains("secret"));
        }
        let too_long = vec![b'x'; MAX_FIELD_BYTES + 1];
        assert!(
            DelimitedReader::new(&too_long, b',', too_long.len())
                .unwrap()
                .next_record()
                .is_err()
        );
        let too_many = ["x"; MAX_FIELDS + 1].join(",");
        assert!(
            DelimitedReader::new(too_many.as_bytes(), b',', 1024)
                .unwrap()
                .next_record()
                .is_err()
        );
        assert!(DelimitedReader::new(b"abcd", b',', 3).is_err());
    }
}
