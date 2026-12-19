use crate::document::formatting::{Alignment, Formatting};

use super::commands::{FormatCommand, Instruction, Located};
use super::errors::ParseError;
use super::lexer::{SourceLine, lex};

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
            "paragraph" | "font" | "color" => {
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::SetFormatting {
                        command: parse_format_command(line)?,
                        persist: false,
                    },
                });
                index += 1;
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
                instructions.push(Located {
                    line: line.number,
                    value: Instruction::Text(line.raw.to_owned()),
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
        ["font", "bold"] => Ok(FormatCommand::Bold(true)),
        ["font", "italic"] => Ok(FormatCommand::Italic(true)),
        ["font", "underline"] => Ok(FormatCommand::Underline(true)),
        ["font", "normal"] => Ok(FormatCommand::Normal),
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

fn looks_like_malformed_command(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or_default();
    matches!(
        first,
        "filename" | "paragraph" | "font" | "color" | "unpack" | "persist" | "repack"
    )
}
