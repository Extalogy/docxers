use std::io::{Cursor, Read};

use docxers::backend::docx::{write_document_xml, write_docx};
use docxers::document::formatting::{Alignment, Formatting};
use docxers::document::model::Document;
use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

#[test]
fn xml_writer_escapes_text_and_emits_formatting() {
    let mut document = Document::new("example");
    let formatting = Formatting {
        font_size: Some(18),
        bold: Some(true),
        italic: Some(true),
        underline: Some(true),
        color: Some("EFEFEF".to_owned()),
        alignment: Some(Alignment::Justify),
    };
    document.push_text("A < B & C".to_owned(), formatting);

    let mut xml = Vec::new();
    write_document_xml(&document, &mut xml).unwrap();
    let xml = String::from_utf8(xml).unwrap();
    assert!(xml.contains("w:val=\"both\""));
    assert!(xml.contains("w:val=\"36\""));
    assert!(xml.contains("w:val=\"EFEFEF\""));
    assert!(xml.contains("A &lt; B &amp; C"));

    let mut reader = Reader::from_str(&xml);
    loop {
        if reader.read_event().unwrap() == Event::Eof {
            break;
        }
    }
}

#[test]
fn creates_a_valid_docx_zip_with_required_parts() {
    let mut document = Document::new("sample");
    document.push_text("DOCX output".to_owned(), Formatting::default());
    let mut bytes = Cursor::new(Vec::new());
    write_docx(&document, &mut bytes).unwrap();

    let mut archive = ZipArchive::new(Cursor::new(bytes.into_inner())).unwrap();
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("DOCX output"));
    assert!(archive.by_name("[Content_Types].xml").is_ok());
    assert!(archive.by_name("_rels/.rels").is_ok());
}
