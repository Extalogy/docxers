//! Source-line splitting used by the parser.

/// A source line with both original and whitespace-trimmed views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLine<'a> {
    /// One-based line number.
    pub number: usize,
    /// Original line without the line terminator.
    pub raw: &'a str,
    /// Line with surrounding whitespace removed.
    pub trimmed: &'a str,
}

/// Splits source into line records while retaining original line content.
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
