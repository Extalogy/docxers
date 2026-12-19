//! Source-line splitting used by the parser.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLine<'a> {
    pub number: usize,
    pub raw: &'a str,
    pub trimmed: &'a str,
}

pub fn lex(source: &str) -> Vec<SourceLine<'_>> {
    source
        .lines()
        .enumerate()
        .map(|(index, raw)| SourceLine {
            number: index + 1,
            raw,
            trimmed: raw.trim(),
        })
        .collect()
}
