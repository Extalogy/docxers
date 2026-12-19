//! Integration tests for source parsing and syntax diagnostics.

use docxers::parse;
use docxers::parser::commands::{Instruction, ListKind, RegionItem};

#[test]
/// Parses the text-block alias and ordinary formatting commands.
fn parses_text_alias_and_commands() {
    let parsed = parse(
        "text begin\nparagraph align justify\nfont size 18\nfont normal\ncolor efefef\nhello\ntext end\n",
    )
    .unwrap();

    assert!(matches!(parsed[0].value, Instruction::TextStart));
    assert!(matches!(parsed[4].value, Instruction::SetFormatting { .. }));
    assert!(matches!(
        parsed[5].value,
        Instruction::Text(ref text) if text == "hello"
    ));
    assert!(matches!(parsed[6].value, Instruction::TextEnd));
}

#[test]
/// Ensures pack definitions produce instructions without leaking body text.
fn parses_pack_definitions_without_content() {
    let parsed = parse("pack core start\nfont italic\ncolor efefef\npack end\n").unwrap();
    assert_eq!(parsed.len(), 1);
    assert!(matches!(
        parsed[0].value,
        Instruction::DefinePack { ref name, .. } if name == "core"
    ));
}

#[test]
/// Reports invalid formatting values and missing block terminators.
fn reports_invalid_values_and_missing_closures_with_lines() {
    let error = parse("text start\nfont size many\ntext end").unwrap_err();
    assert_eq!(error.line, 2);

    let error = parse("text start\nhello").unwrap_err();
    assert_eq!(error.line, 1);
    assert!(error.message.contains("text end"));

    let error = parse("pack core start\nfont italic").unwrap_err();
    assert_eq!(error.line, 1);
    assert!(error.message.contains("pack end"));

    let error = parse("color ff00zz").unwrap_err();
    assert_eq!(error.line, 1);
}

#[test]
/// Rejects command-looking lines with invalid syntax.
fn reports_malformed_commands_instead_of_treating_them_as_text() {
    let error = parse("paragraph align diagonal").unwrap_err();
    assert!(error.message.contains("invalid formatting command"));

    let error = parse("unpack").unwrap_err();
    assert!(error.message.contains("pack-name"));
}

#[test]
/// Accepts both supported persist directive forms.
fn parses_persist_as_a_modifier_for_the_next_style() {
    let inline = parse("persist font bold").unwrap();
    assert!(matches!(
        inline[0].value,
        Instruction::SetFormatting { persist: true, .. }
    ));

    let following_line = parse("persist\nfont italic").unwrap();
    assert!(matches!(
        following_line[0].value,
        Instruction::SetFormatting { persist: true, .. }
    ));
}

#[test]
/// Parses headings, lists, tables, page breaks, links, images, and regions.
fn parses_headings_lists_tables_breaks_links_images_and_regions() {
    let parsed = parse(
        "text start\nheading 2\nA section\n\
         list bullet start\nitem one\nitem two\nlist end\n\
         table start\nrow Name | Value\nrow total | 42\ntable end\n\
         page break\nlink https://example.com | Site\nimage \"assets/cover art.png\" 80 40\ntext end\n\
         header start\nDocument title\nheader end\nfooter start\npage number\nfooter end",
    )
    .unwrap();

    assert!(matches!(
        parsed.iter().find(|i| matches!(i.value, Instruction::List { .. })).unwrap().value,
        Instruction::List { kind: ListKind::Bulleted, ref items } if items.len() == 2
    ));
    assert!(matches!(
        parsed.iter().find(|i| matches!(i.value, Instruction::Table(_))).unwrap().value,
        Instruction::Table(ref rows) if rows.len() == 2 && rows[0].len() == 2
    ));
    assert!(matches!(
        parsed
            .iter()
            .find(|i| matches!(i.value, Instruction::PageBreak))
            .unwrap()
            .value,
        Instruction::PageBreak
    ));
    assert!(matches!(
        parsed.iter().find(|i| matches!(i.value, Instruction::Hyperlink { .. })).unwrap().value,
        Instruction::Hyperlink { ref url, .. } if url == "https://example.com"
    ));
    assert!(matches!(
        parsed.iter().find(|i| matches!(i.value, Instruction::Image { .. })).unwrap().value,
        Instruction::Image { ref path, width_mm: 80, height_mm: 40 } if path == "assets/cover art.png"
    ));
    assert!(matches!(
        parsed.iter().find(|i| matches!(i.value, Instruction::Footer(_))).unwrap().value,
        Instruction::Footer(ref items) if items == &[RegionItem::PageNumber]
    ));
}

#[test]
/// Reports line-numbered errors for malformed document elements.
fn rejects_malformed_document_features_with_line_numbers() {
    let error = parse("text start\nheading 7").unwrap_err();
    assert_eq!(error.line, 2);

    let error = parse("text start\nlist numbered start\nitem one").unwrap_err();
    assert!(error.message.contains("list end"));

    let error =
        parse("text start\ntable start\nrow one | two\nrow only\ntable end\ntext end").unwrap_err();
    assert!(error.message.contains("2 cells"));

    let error = parse("link file:///secret | not allowed").unwrap_err();
    assert!(error.message.contains("HTTP(S)"));
}

#[test]
/// Parses font families and dedicated subscript and superscript runs.
fn parses_font_families_and_subscript_superscript_inline_runs() {
    let parsed = parse(
        "text start\nfont family \"Times New Roman\"\n\
         font subscript >H2O<\nfont superscript >x2<\ntext end",
    )
    .unwrap();
    assert!(matches!(
        parsed[1].value,
        Instruction::SetFormatting { ref command, .. }
            if matches!(command, docxers::parser::commands::FormatCommand::FontFamily(name) if name == "Times New Roman")
    ));
    assert!(matches!(
        parsed[2].value,
        Instruction::RichText(ref segments)
            if segments.len() == 1
                && segments[0].text == "H2O"
                && segments[0].vertical_alignment
                    == Some(docxers::parser::commands::VerticalAlignment::Subscript)
    ));
    assert!(matches!(
        parsed[3].value,
        Instruction::RichText(ref segments)
            if segments.len() == 1
                && segments[0].text == "x2"
                && segments[0].vertical_alignment
                    == Some(docxers::parser::commands::VerticalAlignment::Superscript)
    ));

    let error = parse("text start\nfont family \"\"\ntext end").unwrap_err();
    assert!(error.message.contains("non-empty"));
}

#[test]
/// Keeps plain text and multiple formatted runs in one paragraph.
fn parses_mixed_plain_and_formatted_inline_runs_in_one_paragraph() {
    let parsed =
        parse("text start\nWater H font subscript >2<O and x font superscript >2< tail\ntext end")
            .unwrap();
    assert!(matches!(
        parsed[1].value,
        Instruction::RichText(ref segments)
            if segments.len() == 5
                && segments[0].text == "Water H "
                && segments[1].text == "2"
                && segments[2].text == "O and x "
                && segments[3].text == "2"
                && segments[4].text == " tail"
    ));
}

#[test]
/// Removes unintended indentation around source text lines.
fn trims_unintentional_source_line_indentation() {
    let parsed = parse("text start\n  content starts at the margin  \ntext end").unwrap();
    assert!(matches!(
        parsed[1].value,
        Instruction::Text(ref text) if text == "content starts at the margin"
    ));
}
