use docxers::parse;
use docxers::parser::commands::Instruction;

#[test]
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
fn parses_pack_definitions_without_content() {
    let parsed = parse("pack core start\nfont italic\ncolor efefef\npack end\n").unwrap();
    assert_eq!(parsed.len(), 1);
    assert!(matches!(
        parsed[0].value,
        Instruction::DefinePack { ref name, .. } if name == "core"
    ));
}

#[test]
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
fn reports_malformed_commands_instead_of_treating_them_as_text() {
    let error = parse("paragraph align diagonal").unwrap_err();
    assert!(error.message.contains("invalid formatting command"));

    let error = parse("unpack").unwrap_err();
    assert!(error.message.contains("pack-name"));
}

#[test]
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
