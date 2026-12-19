//! Public interpretation functions and interpreter errors.

use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use image::{ImageFormat, ImageReader};

use crate::document::formatting::Formatting;
use crate::document::model::{
    Block, Document, Image, ListBlock, Paragraph, Run, RunContent, Table, TableCell, TableRow,
};
use crate::parser::commands::{Instruction, Located, RegionItem, VerticalAlignment};

use super::packs::PackStore;
use super::state::InterpreterState;

/// An error encountered while applying instructions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterpretError {
    /// One-based source line where interpretation failed.
    pub line: usize,
    /// Human-readable diagnostic.
    pub message: String,
}

impl fmt::Display for InterpretError {
    /// Formats the source location and interpreter diagnostic.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.message)
    }
}

impl Error for InterpretError {}

/// Interprets instructions, resolving image paths relative to the current directory.
pub fn interpret(instructions: &[Located<Instruction>]) -> Result<Document, InterpretError> {
    interpret_with_asset_dir(instructions, Path::new("."))
}

/// Interprets parsed instructions, resolving image paths relative to `asset_dir`.
pub fn interpret_with_asset_dir(
    instructions: &[Located<Instruction>],
    asset_dir: &Path,
) -> Result<Document, InterpretError> {
    let mut document = Document::new("output");
    let mut state = InterpreterState::default();
    let mut packs = PackStore::default();

    for located in instructions {
        match &located.value {
            Instruction::Filename(name) => document.filename = name.clone(),
            Instruction::DefinePack { name, formatting } => packs
                .insert(name.clone(), formatting.clone())
                .map_err(|message| error(located.line, message))?,
            Instruction::SetFormatting { command, persist } => {
                state.formatting.apply(command.clone());
                if *persist {
                    state.persistent_formatting.apply(command.clone());
                }
            }
            Instruction::Unpack(name) => {
                let pack = packs
                    .get(name)
                    .ok_or_else(|| error(located.line, format!("unknown pack '{name}'")))?;
                state.formatting.overlay(pack);
            }
            Instruction::PageBreak => document.blocks.push(Block::PageBreak),
            Instruction::List { kind, items } => {
                document.blocks.push(Block::List(ListBlock {
                    kind: *kind,
                    items: items
                        .iter()
                        .map(|text| paragraph(text.clone(), &state.formatting))
                        .collect(),
                }));
            }
            Instruction::Table(rows) => document.blocks.push(Block::Table(Table {
                rows: rows
                    .iter()
                    .map(|row| TableRow {
                        cells: row
                            .iter()
                            .map(|text| TableCell {
                                text: text.clone(),
                                formatting: state.formatting.clone(),
                            })
                            .collect(),
                    })
                    .collect(),
            })),
            Instruction::Hyperlink { url, text } => {
                document.blocks.push(Block::Paragraph(Paragraph {
                    runs: vec![Run {
                        content: RunContent::Hyperlink {
                            url: url.clone(),
                            text: text.clone(),
                        },
                        formatting: state.formatting.clone(),
                    }],
                    formatting: state.formatting.clone(),
                }));
            }
            Instruction::Image {
                path,
                width_mm,
                height_mm,
            } => {
                let image = load_image(asset_dir, path, *width_mm, *height_mm)
                    .map_err(|message| error(located.line, message))?;
                document.blocks.push(Block::Image(image));
            }
            Instruction::Header(items) => {
                if document.header.is_some() {
                    return Err(error(located.line, "header is defined more than once"));
                }
                document.header = Some(region_paragraphs(items));
            }
            Instruction::Footer(items) => {
                if document.footer.is_some() {
                    return Err(error(located.line, "footer is defined more than once"));
                }
                document.footer = Some(region_paragraphs(items));
            }
            Instruction::TextStart => {
                state.text_scope = true;
                state.formatting = state.persistent_formatting.clone();
            }
            Instruction::TextEnd => {
                state.text_scope = false;
                state.formatting = state.persistent_formatting.clone();
            }
            Instruction::Text(text) => {
                let formatting = if state.text_scope {
                    state.formatting.clone()
                } else {
                    Formatting::default()
                };
                document.push_text(text.clone(), formatting);
            }
            Instruction::RichText(segments) => {
                let base_formatting = if state.text_scope {
                    state.formatting.clone()
                } else {
                    Formatting::default()
                };
                let runs = segments
                    .iter()
                    .map(|segment| {
                        let mut formatting = base_formatting.clone();
                        match segment.vertical_alignment {
                            Some(VerticalAlignment::Subscript) => {
                                formatting.subscript = Some(true);
                                formatting.superscript = Some(false);
                            }
                            Some(VerticalAlignment::Superscript) => {
                                formatting.subscript = Some(false);
                                formatting.superscript = Some(true);
                            }
                            None => {}
                        }
                        Run {
                            content: RunContent::Text(segment.text.clone()),
                            formatting,
                        }
                    })
                    .collect();
                document.blocks.push(Block::Paragraph(Paragraph {
                    runs,
                    formatting: base_formatting,
                }));
            }
        }
    }

    Ok(document)
}

/// Creates a paragraph with one text run and copied formatting.
fn paragraph(text: String, formatting: &Formatting) -> Paragraph {
    Paragraph {
        runs: vec![Run {
            content: RunContent::Text(text),
            formatting: formatting.clone(),
        }],
        formatting: formatting.clone(),
    }
}

/// Converts header/footer source items into document paragraphs.
fn region_paragraphs(items: &[RegionItem]) -> Vec<Paragraph> {
    items
        .iter()
        .map(|item| {
            let content = match item {
                RegionItem::Text(text) => RunContent::Text(text.clone()),
                RegionItem::PageNumber => RunContent::PageNumber,
            };
            Paragraph {
                runs: vec![Run {
                    content,
                    formatting: Formatting::default(),
                }],
                formatting: Formatting::default(),
            }
        })
        .collect()
}

/// Loads a supported PNG or JPEG asset and converts millimetres to EMUs.
fn load_image(
    asset_dir: &Path,
    source_path: &str,
    width_mm: u32,
    height_mm: u32,
) -> Result<Image, String> {
    let source_path = Path::new(source_path);
    let path: PathBuf = if source_path.is_absolute() {
        source_path.to_path_buf()
    } else {
        asset_dir.join(source_path)
    };
    let reader = ImageReader::open(&path)
        .map_err(|error| format!("cannot open image '{}': {error}", path.display()))?
        .with_guessed_format()
        .map_err(|error| {
            format!(
                "cannot detect image format for '{}': {error}",
                path.display()
            )
        })?;
    let format = reader
        .format()
        .ok_or_else(|| format!("unsupported or unknown image format: '{}'", path.display()))?;
    let (pixel_width, pixel_height) = reader.into_dimensions().map_err(|error| {
        format!(
            "cannot read image dimensions for '{}': {error}",
            path.display()
        )
    })?;
    let (extension, content_type) = match format {
        ImageFormat::Png => ("png", "image/png"),
        ImageFormat::Jpeg => ("jpg", "image/jpeg"),
        _ => {
            return Err(format!(
                "unsupported image format for '{}'; use PNG or JPEG",
                path.display()
            ));
        }
    };
    if pixel_width == 0 || pixel_height == 0 {
        return Err(format!(
            "image has invalid dimensions: '{}'",
            path.display()
        ));
    }
    let data = fs::read(&path)
        .map_err(|error| format!("cannot read image '{}': {error}", path.display()))?;
    Ok(Image {
        extension: extension.to_owned(),
        content_type: content_type.to_owned(),
        data,
        width_emu: width_mm * 36_000,
        height_emu: height_mm * 36_000,
    })
}

/// Constructs an interpreter error associated with a source line.
fn error(line: usize, message: impl Into<String>) -> InterpretError {
    InterpretError {
        line,
        message: message.into(),
    }
}
