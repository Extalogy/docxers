//! Recursive line-oriented syntax parsing implementation.

use crate::document::formatting::{Alignment, Formatting};

use super::commands::{
    FormatCommand, InlineSegment, Instruction, ListKind, Located, RegionItem, VerticalAlignment,
};
use super::errors::ParseError;
use super::lexer::{SourceLine, lex};

/// Parses source text into line-numbered instructions.
pub fn parse(source: &str) -> Result<Vec<Located<Instruction>>, ParseError> {
    let lines = lex(source);
    let mut instructions = Vec::new();
    let mut text_start = None;
    let mut index = 0;

    while index < lines.len() {
        let line = &lines[index];
        let words: Vec<_> = line.trimmed.split_whitespace().collect();
        if words.is_empty() {
            instructions.push(Located {
                line: line.number,
                value: Instruction::Text(String::new()),
            });
            index += 1;
            continue;
        }

        match words[0] {
            "pack" if words.len() == 3 && words[2] == "start" => {
                if text_start.is_some() {
                    return Err(ParseError::new(
                        line.number,
                        "pack definitions must be outside text blocks",
                    ));
                }
                let name = validate_name(words[1], line.number)?;
                let start_line = line.number;
                let mut formatting = Formatting::default();
                index += 1;
                let mut closed = false;
                while index < lines.len() {
                    let pack_line = &lines[index];
                    if pack_line.trimmed == "pack end" {
                        closed = true;
                        index += 1;
                        break;
                    }
                    let command = parse_format_command(pack_line)?;
                    formatting.apply(command);
                    index += 1;
                }
                if !closed {
                    return Err(ParseError::new(
                        start_line,
                        format!("pack '{name}' is missing 'pack end'"),
                    ));
                }
                instructions.push(Located {
                    line: start_line,
                    value: Instruction::DefinePack { name, formatting },
                });
            }
            "pack" => {
                return Err(ParseError::new(
                    line.number,
                    "expected 'pack <name> start' or 'pack end'",
                ));
            }
            "text" if words == ["text", "start"] || words == ["text", "begin"] => {
                if text_start.replace(line.number).is_some() {
                    return Err(ParseError::new(line.number, "text blocks cannot be nested"));
                }
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::TextStart,
                });
                index += 1;
            }
            "text" if words == ["text", "end"] => {
                if text_start.take().is_none() {
                    return Err(ParseError::new(
                        line.number,
                        "'text end' without a matching text block",
                    ));
                }
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::TextEnd,
                });
                index += 1;
            }
            "text" => {
                return Err(ParseError::new(
                    line.number,
                    "expected 'text start', 'text begin', or 'text end'",
                ));
            }
            "filename" => {
                if text_start.is_some() {
                    return Err(ParseError::new(
                        line.number,
                        "filename must be specified outside a text block",
                    ));
                }
                if words.len() != 2 {
                    return Err(ParseError::new(line.number, "expected 'filename <name>'"));
                }
                validate_name(words[1], line.number)?;
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::Filename(words[1].to_owned()),
                });
                index += 1;
            }
            "paragraph" | "font" | "color" | "heading" => {
                let instruction = match parse_inline_segments(line.trimmed, line.number)? {
                    Some(segments) => Instruction::RichText(segments),
                    None => Instruction::SetFormatting {
                        command: parse_format_command(line)?,
                        persist: false,
                    },
                };
                instructions.push(Located {
                    line: line.number,
                    value: instruction,
                });
                index += 1;
            }
            "page" if words == ["page", "break"] => {
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::PageBreak,
                });
                index += 1;
            }
            "page" if words == ["page", "number"] => {
                return Err(ParseError::new(
                    line.number,
                    "'page number' is only valid inside a header or footer",
                ));
            }
            "list" if words.len() == 3 && words[2] == "start" => {
                if text_start.is_none() {
                    return Err(ParseError::new(
                        line.number,
                        "lists must be inside a text block",
                    ));
                }
                let kind = match words[1] {
                    "bullet" | "bullets" => ListKind::Bulleted,
                    "number" | "numbered" => ListKind::Numbered,
                    _ => {
                        return Err(ParseError::new(
                            line.number,
                            "expected 'list bullet start' or 'list numbered start'",
                        ));
                    }
                };
                let (items, next) = parse_list(&lines, index, line.number)?;
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::List { kind, items },
                });
                index = next;
            }
            "list" => {
                return Err(ParseError::new(
                    line.number,
                    "expected 'list bullet start', 'list numbered start', or 'list end'",
                ));
            }
            "table" if words == ["table", "start"] => {
                if text_start.is_none() {
                    return Err(ParseError::new(
                        line.number,
                        "tables must be inside a text block",
                    ));
                }
                let (rows, next) = parse_table(&lines, index, line.number)?;
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::Table(rows),
                });
                index = next;
            }
            "table" => {
                return Err(ParseError::new(
                    line.number,
                    "expected 'table start' or 'table end'",
                ));
            }
            "link" | "hyperlink" => {
                instructions.push(Located {
                    line: line.number,
                    value: parse_hyperlink(line)?,
                });
                index += 1;
            }
            "image" => {
                instructions.push(Located {
                    line: line.number,
                    value: parse_image(line)?,
                });
                index += 1;
            }
            "header" if words == ["header", "start"] => {
                if text_start.is_some() {
                    return Err(ParseError::new(
                        line.number,
                        "header definitions must be outside text blocks",
                    ));
                }
                let (items, next) = parse_region(&lines, index, "header")?;
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::Header(items),
                });
                index = next;
            }
            "footer" if words == ["footer", "start"] => {
                if text_start.is_some() {
                    return Err(ParseError::new(
                        line.number,
                        "footer definitions must be outside text blocks",
                    ));
                }
                let (items, next) = parse_region(&lines, index, "footer")?;
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::Footer(items),
                });
                index = next;
            }
            "header" | "footer" => {
                return Err(ParseError::new(
                    line.number,
                    "expected 'header start' or 'footer start'",
                ));
            }
            "persist" => {
                let (command, command_line, consumed) = if words.len() == 1 {
                    let next = lines.get(index + 1).ok_or_else(|| {
                        ParseError::new(
                            line.number,
                            "'persist' must be followed by a formatting command",
                        )
                    })?;
                    (parse_format_command(next)?, next.number, 2)
                } else {
                    let remainder = line
                        .trimmed
                        .strip_prefix("persist")
                        .expect("matched persist command")
                        .trim_start();
                    let style_line = SourceLine {
                        number: line.number,
                        raw: remainder,
                        trimmed: remainder,
                    };
                    (parse_format_command(&style_line)?, line.number, 1)
                };
                instructions.push(Located {
                    line: command_line,
                    value: Instruction::SetFormatting {
                        command,
                        persist: true,
                    },
                });
                index += consumed;
            }
            "unpack" => {
                if words.len() != 2 {
                    return Err(ParseError::new(
                        line.number,
                        "expected 'unpack <pack-name>'",
                    ));
                }
                let name = validate_name(words[1], line.number)?;
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::Unpack(name),
                });
                index += 1;
            }
            "repack" => {
                return Err(ParseError::new(
                    line.number,
                    "'repack' is no longer supported; pack formatting resets at 'text end'",
                ));
            }
            "row" | "item" => {
                return Err(ParseError::new(
                    line.number,
                    format!("'{0}' is only valid inside a matching block", words[0]),
                ));
            }
            "pack end" => {
                return Err(ParseError::new(
                    line.number,
                    "'pack end' without a pack definition",
                ));
            }
            _ => {
                if looks_like_malformed_command(line.trimmed) {
                    return Err(ParseError::new(line.number, "invalid command"));
                }
                if let Some(segments) = parse_inline_segments(line.trimmed, line.number)? {
                    instructions.push(Located {
                        line: line.number,
                        value: Instruction::RichText(segments),
                    });
                    index += 1;
                    continue;
                }
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::Text(line.trimmed.to_owned()),
                });
                index += 1;
            }
        }
    }

    if let Some(start_line) = text_start {
        return Err(ParseError::new(
            start_line,
            "text block is missing 'text end'",
        ));
    }
    Ok(instructions)
}

/// Parses and validates a single formatting command.
fn parse_format_command(line: &SourceLine<'_>) -> Result<FormatCommand, ParseError> {
    let words: Vec<_> = line.trimmed.split_whitespace().collect();
    let invalid = || {
        ParseError::new(
            line.number,
            format!("invalid formatting command '{}'", line.trimmed),
        )
    };
    match words.as_slice() {
        ["paragraph", "align", "left"] => Ok(FormatCommand::Alignment(Alignment::Left)),
        ["paragraph", "align", "center"] => Ok(FormatCommand::Alignment(Alignment::Center)),
        ["paragraph", "align", "right"] => Ok(FormatCommand::Alignment(Alignment::Right)),
        ["paragraph", "align", "justify"] => Ok(FormatCommand::Alignment(Alignment::Justify)),
        ["font", "size", size] => {
            let size = size.parse::<u32>().map_err(|_| invalid())?;
            if !(1..=1638).contains(&size) {
                return Err(ParseError::new(
                    line.number,
                    "font size must be between 1 and 1638 points",
                ));
            }
            Ok(FormatCommand::FontSize(size))
        }
        ["font", "family", ..] => Ok(FormatCommand::FontFamily(parse_font_family(line)?)),
        ["font", "bold"] => Ok(FormatCommand::Bold(true)),
        ["font", "italic"] => Ok(FormatCommand::Italic(true)),
        ["font", "underline"] => Ok(FormatCommand::Underline(true)),
        ["font", "normal"] => Ok(FormatCommand::Normal),
        ["heading", level] => {
            let level = level.parse::<u8>().map_err(|_| invalid())?;
            if !(1..=6).contains(&level) {
                return Err(ParseError::new(
                    line.number,
                    "heading level must be between 1 and 6",
                ));
            }
            Ok(FormatCommand::Heading(level))
        }
        ["color", color] => {
            if color.len() != 6 || !color.chars().all(|character| character.is_ascii_hexdigit()) {
                return Err(ParseError::new(
                    line.number,
                    "color must be a six-digit hexadecimal RGB value",
                ));
            }
            Ok(FormatCommand::Color(color.to_ascii_uppercase()))
        }
        _ => Err(invalid()),
    }
}

/// Extracts and validates the font-family value from a source line.
fn parse_font_family(line: &SourceLine<'_>) -> Result<String, ParseError> {
    let value = line
        .trimmed
        .strip_prefix("font family")
        .expect("matched font family")
        .trim();
    let family = if value.starts_with('"') || value.ends_with('"') {
        if !(value.starts_with('"') && value.ends_with('"')) || value.len() < 3 {
            return Err(ParseError::new(
                line.number,
                "font family quotes must enclose a non-empty name",
            ));
        }
        &value[1..value.len() - 1]
    } else {
        value
    };
    if family.trim().is_empty() || family.chars().any(char::is_control) {
        return Err(ParseError::new(
            line.number,
            "font family must be a non-empty name without control characters",
        ));
    }
    Ok(family.to_owned())
}

/// Splits one source line into plain, subscript, and superscript text runs.
fn parse_inline_segments(
    line: &str,
    line_number: usize,
) -> Result<Option<Vec<InlineSegment>>, ParseError> {
    const SUBSCRIPT: &str = "font subscript >";
    const SUPERSCRIPT: &str = "font superscript >";
    let mut segments = Vec::new();
    let mut remaining = line;

    loop {
        let subscript = remaining
            .find(SUBSCRIPT)
            .map(|index| (index, SUBSCRIPT.len(), VerticalAlignment::Subscript));
        let superscript = remaining
            .find(SUPERSCRIPT)
            .map(|index| (index, SUPERSCRIPT.len(), VerticalAlignment::Superscript));
        let next = match (subscript, superscript) {
            (Some(left), Some(right)) => Some(if left.0 <= right.0 { left } else { right }),
            (Some(found), None) | (None, Some(found)) => Some(found),
            (None, None) => None,
        };
        let Some((index, marker_len, vertical_alignment)) = next else {
            if segments.is_empty() {
                return Ok(None);
            }
            if !remaining.is_empty() {
                segments.push(InlineSegment {
                    text: remaining.to_owned(),
                    vertical_alignment: None,
                });
            }
            return Ok(Some(segments));
        };

        if index > 0 {
            segments.push(InlineSegment {
                text: remaining[..index].to_owned(),
                vertical_alignment: None,
            });
        }
        let content_start = index + marker_len;
        let content = &remaining[content_start..];
        let end = content.find('<').ok_or_else(|| {
            ParseError::new(
                line_number,
                "inline-formatted text is missing its closing '<'",
            )
        })?;
        if end == 0 {
            return Err(ParseError::new(
                line_number,
                "inline-formatted text cannot be empty",
            ));
        }
        segments.push(InlineSegment {
            text: content[..end].to_owned(),
            vertical_alignment: Some(vertical_alignment),
        });
        remaining = &content[end + 1..];
    }
}

/// Validates a pack or document filename token.
fn validate_name(name: &str, line: usize) -> Result<String, ParseError> {
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return Err(ParseError::new(
            line,
            "names may contain only ASCII letters, digits, '_' and '-'",
        ));
    }
    Ok(name.to_owned())
}

/// Detects known command keywords that were written with invalid syntax.
fn looks_like_malformed_command(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or_default();
    matches!(
        first,
        "filename"
            | "paragraph"
            | "font"
            | "color"
            | "heading"
            | "unpack"
            | "persist"
            | "repack"
            | "page"
            | "list"
            | "table"
            | "link"
            | "hyperlink"
            | "image"
            | "header"
            | "footer"
    )
}

/// Reads list items through the matching `list end` line.
fn parse_list(
    lines: &[SourceLine<'_>],
    start_index: usize,
    start_line: usize,
) -> Result<(Vec<String>, usize), ParseError> {
    let mut items = Vec::new();
    let mut index = start_index + 1;
    while index < lines.len() {
        let line = &lines[index];
        if line.trimmed == "list end" {
            if items.is_empty() {
                return Err(ParseError::new(
                    start_line,
                    "a list must contain at least one item",
                ));
            }
            return Ok((items, index + 1));
        }
        if let Some(item) = line.trimmed.strip_prefix("item") {
            if item.is_empty() || item.starts_with(char::is_whitespace) {
                items.push(item.trim_start().to_owned());
            } else {
                return Err(ParseError::new(line.number, "expected 'item <text>'"));
            }
        } else {
            return Err(ParseError::new(
                line.number,
                "expected 'item <text>' or 'list end'",
            ));
        }
        index += 1;
    }
    Err(ParseError::new(start_line, "list is missing 'list end'"))
}

/// Reads table rows and validates a consistent number of cells.
fn parse_table(
    lines: &[SourceLine<'_>],
    start_index: usize,
    start_line: usize,
) -> Result<(Vec<Vec<String>>, usize), ParseError> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut index = start_index + 1;
    while index < lines.len() {
        let line = &lines[index];
        if line.trimmed == "table end" {
            if rows.is_empty() {
                return Err(ParseError::new(
                    start_line,
                    "a table must contain at least one row",
                ));
            }
            return Ok((rows, index + 1));
        }
        let Some(row) = line.trimmed.strip_prefix("row") else {
            return Err(ParseError::new(
                line.number,
                "expected 'row <cell> | <cell>' or 'table end'",
            ));
        };
        if !row.starts_with(char::is_whitespace) {
            return Err(ParseError::new(
                line.number,
                "expected 'row <cell> | <cell>'",
            ));
        }
        let cells: Vec<String> = row
            .trim()
            .split('|')
            .map(|cell| cell.trim().to_owned())
            .collect();
        if cells.is_empty() || cells.iter().any(String::is_empty) {
            return Err(ParseError::new(line.number, "table cells cannot be empty"));
        }
        if let Some(expected) = rows
            .first()
            .map(Vec::len)
            .filter(|expected| cells.len() != *expected)
        {
            return Err(ParseError::new(
                line.number,
                format!("table rows must all contain {expected} cells"),
            ));
        }
        rows.push(cells);
        index += 1;
    }
    Err(ParseError::new(start_line, "table is missing 'table end'"))
}

/// Reads header or footer items through the matching end marker.
fn parse_region(
    lines: &[SourceLine<'_>],
    start_index: usize,
    region: &str,
) -> Result<(Vec<RegionItem>, usize), ParseError> {
    let start_line = lines[start_index].number;
    let mut items = Vec::new();
    let mut index = start_index + 1;
    while index < lines.len() {
        let line = &lines[index];
        if line.trimmed == format!("{region} end") {
            return Ok((items, index + 1));
        }
        if line.trimmed == "page number" {
            items.push(RegionItem::PageNumber);
        } else if line.trimmed == "header start" || line.trimmed == "footer start" {
            return Err(ParseError::new(
                line.number,
                "header/footer blocks cannot be nested",
            ));
        } else {
            items.push(RegionItem::Text(line.raw.to_owned()));
        }
        index += 1;
    }
    Err(ParseError::new(
        start_line,
        format!("{region} block is missing '{region} end'"),
    ))
}

/// Parses and validates an HTTP(S) link and its visible label.
fn parse_hyperlink(line: &SourceLine<'_>) -> Result<Instruction, ParseError> {
    let (_, value) = line
        .trimmed
        .split_once(char::is_whitespace)
        .ok_or_else(|| ParseError::new(line.number, "expected 'link <url> | <label>'"))?;
    let (url, text) = value
        .split_once('|')
        .ok_or_else(|| ParseError::new(line.number, "expected 'link <url> | <label>'"))?;
    let url = url.trim();
    let text = text.trim();
    if !(url.starts_with("https://") || url.starts_with("http://"))
        || url.chars().any(char::is_whitespace)
        || url.ends_with("://")
        || text.is_empty()
    {
        return Err(ParseError::new(
            line.number,
            "hyperlinks require an HTTP(S) URL and non-empty label",
        ));
    }
    Ok(Instruction::Hyperlink {
        url: url.to_owned(),
        text: text.to_owned(),
    })
}

/// Parses an image path and display dimensions in millimetres.
fn parse_image(line: &SourceLine<'_>) -> Result<Instruction, ParseError> {
    let value = line
        .trimmed
        .strip_prefix("image")
        .ok_or_else(|| {
            ParseError::new(
                line.number,
                "expected 'image <path> <width-mm> <height-mm>'",
            )
        })?
        .trim_start();
    let tokens: Vec<_> = value.split_whitespace().collect();
    if tokens.len() < 3 {
        return Err(ParseError::new(
            line.number,
            "expected 'image <path> <width-mm> <height-mm>'",
        ));
    }
    let height_mm = tokens[tokens.len() - 1].parse::<u32>().map_err(|_| {
        ParseError::new(
            line.number,
            "image height must be a positive number of millimetres",
        )
    })?;
    let width_mm = tokens[tokens.len() - 2].parse::<u32>().map_err(|_| {
        ParseError::new(
            line.number,
            "image width must be a positive number of millimetres",
        )
    })?;
    if !(1..=2000).contains(&width_mm) || !(1..=2000).contains(&height_mm) {
        return Err(ParseError::new(
            line.number,
            "image dimensions must be between 1 and 2000 millimetres",
        ));
    }
    let mut path = tokens[..tokens.len() - 2].join(" ");
    if path.starts_with('"') || path.ends_with('"') {
        if !(path.starts_with('"') && path.ends_with('"')) {
            return Err(ParseError::new(
                line.number,
                "image path has unmatched quotes",
            ));
        }
        path = path[1..path.len() - 1].to_owned();
    }
    if path.is_empty() {
        return Err(ParseError::new(line.number, "image path cannot be empty"));
    }
    Ok(Instruction::Image {
        path,
        width_mm,
        height_mm,
    })
}
