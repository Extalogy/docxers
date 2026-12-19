//! Integration tests for formatting packs and text-scope behavior.

use docxers::document::formatting::Alignment;
use docxers::document::model::{Block, Paragraph};
use docxers::{interpret, parse};

/// Parses and interprets a source fixture expected to be valid.
fn compile(source: &str) -> docxers::document::Document {
    interpret(&parse(source).unwrap()).unwrap()
}

/// Returns a paragraph block or fails with a useful test diagnostic.
fn paragraph(document: &docxers::document::Document, index: usize) -> &Paragraph {
    match &document.blocks[index] {
        Block::Paragraph(paragraph) => paragraph,
        _ => panic!("expected paragraph at block {index}"),
    }
}

#[test]
/// Verifies that pack properties override prior values and preserve others.
fn defines_and_applies_pack_with_property_precedence() {
    let document = compile(
        "pack core start\nparagraph align justify\nfont italic\ncolor efefef\nfont size 15\npack end\n\
         text start\nfont size 18\nunpack core\nhello\ntext end",
    );
    let formatting = &paragraph(&document, 0).runs[0].formatting;
    assert_eq!(formatting.font_size, Some(15));
    assert_eq!(formatting.italic, Some(true));
    assert_eq!(formatting.color.as_deref(), Some("EFEFEF"));
    assert_eq!(
        paragraph(&document, 0).formatting.alignment,
        Some(Alignment::Justify)
    );
}

#[test]
/// Verifies that text-end resets local and pack formatting automatically.
fn text_end_resets_pack_and_local_formatting_without_repack() {
    let document = compile(
        "pack core start\nfont italic\ncolor efefef\npack end\n\
         text start\nunpack core\nfont size 18\nformatted\ntext end\nplain",
    );
    assert_eq!(document.blocks.len(), 2);
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.italic,
        Some(true)
    );
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.font_size,
        Some(18)
    );
    assert_eq!(
        paragraph(&document, 1).runs[0].formatting,
        Default::default()
    );
}

#[test]
/// Verifies persistent properties are inherited by subsequent text blocks.
fn persisted_formatting_survives_text_end_and_is_inherited_by_next_block() {
    let document = compile(
        "persist font bold\npersist\ncolor ff0000\n\
         text start\nfont italic\nfirst block\ntext end\n\
         text start\nsecond block\ntext end\nplain",
    );
    assert_eq!(document.blocks.len(), 3);
    assert_eq!(paragraph(&document, 0).runs[0].formatting.bold, Some(true));
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.italic,
        Some(true)
    );
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.color.as_deref(),
        Some("FF0000")
    );
    assert_eq!(paragraph(&document, 1).runs[0].formatting.bold, Some(true));
    assert_eq!(paragraph(&document, 1).runs[0].formatting.italic, None);
    assert_eq!(
        paragraph(&document, 1).runs[0].formatting.color.as_deref(),
        Some("FF0000")
    );
    assert_eq!(
        paragraph(&document, 2).runs[0].formatting,
        Default::default()
    );
}

#[test]
/// Allows persistent properties to be declared inside a text block.
fn persistent_style_can_be_declared_inside_a_text_block() {
    let document = compile(
        "text start\npersist font italic\nfont size 18\nfirst\ntext end\n\
         text start\nsecond\ntext end",
    );
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.italic,
        Some(true)
    );
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.font_size,
        Some(18)
    );
    assert_eq!(
        paragraph(&document, 1).runs[0].formatting.italic,
        Some(true)
    );
    assert_eq!(paragraph(&document, 1).runs[0].formatting.font_size, None);
}

#[test]
/// Ensures a pack overrides a persistent property for only one block.
fn pack_values_override_persistent_values_only_inside_the_block() {
    let document = compile(
        "persist color ff0000\npack dark start\ncolor 000000\npack end\n\
         text start\nunpack dark\npacked\ntext end\n\
         text start\ninherited\ntext end",
    );
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.color.as_deref(),
        Some("000000")
    );
    assert_eq!(
        paragraph(&document, 1).runs[0].formatting.color.as_deref(),
        Some("FF0000")
    );
}

#[test]
/// Ensures a persistent font family remains set between text blocks.
fn persistent_font_family_survives_text_block_boundaries() {
    let document = compile(
        "persist font family \"Times New Roman\"\n\
         text start\nfirst block\ntext end\n\
         text start\nsecond block\ntext end",
    );
    assert_eq!(
        paragraph(&document, 0).runs[0]
            .formatting
            .font_family
            .as_deref(),
        Some("Times New Roman")
    );
    assert_eq!(
        paragraph(&document, 1).runs[0]
            .formatting
            .font_family
            .as_deref(),
        Some("Times New Roman")
    );
}

#[test]
/// Verifies packs compose while new blocks start with default local styling.
fn packs_can_be_composed_and_independent_text_blocks_are_plain_by_default() {
    let document = compile(
        "pack first start\nfont bold\npack end\npack second start\nfont italic\npack end\n\
         text start\nunpack first\nunpack second\nfirst block\ntext end\n\
         text start\nsecond block\ntext end\noutside",
    );
    assert_eq!(paragraph(&document, 0).runs[0].formatting.bold, Some(true));
    assert_eq!(
        paragraph(&document, 0).runs[0].formatting.italic,
        Some(true)
    );
    assert_eq!(
        paragraph(&document, 1).runs[0].formatting,
        Default::default()
    );
    assert_eq!(
        paragraph(&document, 2).runs[0].formatting,
        Default::default()
    );
}

#[test]
/// Reports unknown packs and duplicate pack names.
fn reports_unknown_packs_and_duplicate_definitions() {
    let error = interpret(&parse("text start\nunpack missing\ntext end").unwrap()).unwrap_err();
    assert!(error.message.contains("unknown pack"));

    let duplicate =
        parse("pack core start\nfont bold\npack end\npack core start\nfont italic\npack end");
    let error = interpret(&duplicate.unwrap()).unwrap_err();
    assert!(error.message.contains("already defined"));
}

#[test]
/// Checks the documented example produces the expected formatted paragraphs.
fn parse_and_interpret_example_input_without_repack() {
    let document = compile(
        "pack core start\nparagraph align justify\nfont italic\ncolor efefef\npack end\n\
         filename DOCXRS_TEST\ntext start\nunpack core\nfont size 18\n\
         hello world from the right side\ntext end\nhello, this line is plain",
    );
    assert_eq!(document.filename, "DOCXRS_TEST");
    assert_eq!(document.blocks.len(), 2);
    let first = paragraph(&document, 0);
    assert_eq!(first.formatting.alignment, Some(Alignment::Justify));
    assert_eq!(first.runs[0].formatting.font_size, Some(18));
    assert_eq!(first.runs[0].formatting.italic, Some(true));
    assert_eq!(first.runs[0].formatting.color.as_deref(), Some("EFEFEF"));
    assert_eq!(
        paragraph(&document, 1).runs[0].formatting,
        Default::default()
    );
}

#[test]
/// Rejects the retired repack directive and incomplete persist directives.
fn rejects_repack_and_dangling_persist_directives() {
    let error = parse("repack core").unwrap_err();
    assert!(error.message.contains("no longer supported"));

    let error = parse("persist").unwrap_err();
    assert!(error.message.contains("followed by a formatting command"));

    let error = parse("persist\nunpack core").unwrap_err();
    assert!(error.message.contains("invalid formatting command"));
}
