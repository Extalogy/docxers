//! Integration tests for document serialization and DOCX package output.

use std::io::{Cursor, Read};

use docxers::backend::docx::{write_document_xml, write_docx};
use docxers::document::formatting::{Alignment, Formatting};
use docxers::document::model::Block;
use docxers::document::model::Document;
use docxers::{interpret, interpret_with_asset_dir, parse};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::fs;
use zip::ZipArchive;

#[test]
/// Ensures text is XML-escaped and run and paragraph formatting is serialized.
fn xml_writer_escapes_text_and_emits_formatting() {
    let mut document = Document::new("example");
    let formatting = Formatting {
        font_size: Some(18),
        font_family: Some("Times New Roman".to_owned()),
        bold: Some(true),
        italic: Some(true),
        underline: Some(true),
        subscript: None,
        superscript: None,
        color: Some("EFEFEF".to_owned()),
        alignment: Some(Alignment::Justify),
        heading_level: None,
    };
    document.push_text("A < B & C".to_owned(), formatting);

    let mut xml = Vec::new();
    write_document_xml(&document, &mut xml).unwrap();
    let xml = String::from_utf8(xml).unwrap();
    assert!(xml.contains("w:val=\"both\""));
    assert!(xml.contains("w:val=\"36\""));
    assert!(xml.contains("w:val=\"EFEFEF\""));
    assert!(xml.contains("w:ascii=\"Times New Roman\""));
    assert!(xml.contains("A &lt; B &amp; C"));

    let mut reader = Reader::from_str(&xml);
    loop {
        if reader.read_event().unwrap() == Event::Eof {
            break;
        }
    }
}

#[test]
/// Ensures font-family and vertical-alignment properties reach DOCX runs.
fn serializes_font_family_and_inline_subscript() {
    let source = "text start\nfont family \"Times New Roman\"\n\
                  font subscript >H2O<\nfont superscript >x2<\ntext end";
    let document = interpret(&parse(source).unwrap()).unwrap();
    let mut bytes = Cursor::new(Vec::new());
    write_docx(&document, &mut bytes).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes.into_inner())).unwrap();
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("w:ascii=\"Times New Roman\""));
    assert!(xml.contains("w:val=\"subscript\""));
    assert!(xml.contains("w:val=\"superscript\""));
    assert!(xml.contains(">H2O<"));
    assert!(xml.contains(">x2<"));
}

#[test]
/// Ensures surrounding source indentation is absent from generated WML text.
fn generated_paragraph_text_has_no_unintended_leading_spaces() {
    let document =
        interpret(&parse("text start\n  content starts at the margin  \ntext end").unwrap())
            .unwrap();
    let mut xml = Vec::new();
    write_document_xml(&document, &mut xml).unwrap();
    let xml = String::from_utf8(xml).unwrap();
    assert!(xml.contains(">content starts at the margin<"));
    assert!(!xml.contains(">  content starts"));
}

#[test]
/// Ensures a minimal document contains the required DOCX package parts.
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

#[test]
/// Ensures block and package parts are generated for common Word elements.
fn serializes_headings_lists_tables_page_breaks_links_and_page_regions() {
    let source = "header start\nQuarterly report\nheader end\n\
                  footer start\npage number\nfooter end\n\
                  text start\nheading 1\nSummary\n\
                  list bullet start\nitem alpha\nitem beta\nlist end\n\
                  table start\nrow Metric | Value\nrow Total | 42\ntable end\n\
                  page break\nlink https://example.com | Visit site\ntext end";
    let document = interpret(&parse(source).unwrap()).unwrap();
    assert!(matches!(document.blocks[0], Block::Paragraph(_)));
    assert!(matches!(document.blocks[1], Block::List(_)));
    assert!(matches!(document.blocks[2], Block::Table(_)));
    assert!(matches!(document.blocks[3], Block::PageBreak));
    assert!(document.header.is_some());
    assert!(document.footer.is_some());

    let mut bytes = Cursor::new(Vec::new());
    write_docx(&document, &mut bytes).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes.into_inner())).unwrap();
    let mut document_xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut document_xml)
        .unwrap();
    assert!(document_xml.contains("w:val=\"Heading1\""));
    assert!(document_xml.contains("w:numId"));
    assert!(document_xml.contains("<w:tbl>"));
    assert!(document_xml.contains("w:type=\"page\""));
    assert!(document_xml.contains("w:hyperlink"));

    let mut numbering_xml = String::new();
    archive
        .by_name("word/numbering.xml")
        .unwrap()
        .read_to_string(&mut numbering_xml)
        .unwrap();
    assert!(numbering_xml.contains("w:numFmt w:val=\"bullet\""));
    assert!(archive.by_name("word/styles.xml").is_ok());
    assert!(archive.by_name("word/header1.xml").is_ok());

    let mut footer_xml = String::new();
    archive
        .by_name("word/footer1.xml")
        .unwrap()
        .read_to_string(&mut footer_xml)
        .unwrap();
    assert!(footer_xml.contains("w:instr=\" PAGE \""));

    let mut relationships_xml = String::new();
    archive
        .by_name("word/_rels/document.xml.rels")
        .unwrap()
        .read_to_string(&mut relationships_xml)
        .unwrap();
    assert!(relationships_xml.contains("TargetMode=\"External\""));
    assert!(relationships_xml.contains("https://example.com"));

    let xml_parts: Vec<String> = archive
        .file_names()
        .filter(|name| name.ends_with(".xml") || name.ends_with(".rels"))
        .map(str::to_owned)
        .collect();
    for part_name in xml_parts {
        let mut xml = String::new();
        archive
            .by_name(&part_name)
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let mut reader = Reader::from_str(&xml);
        loop {
            if reader.read_event().unwrap() == Event::Eof {
                break;
            }
        }
    }
}

#[test]
/// Ensures PNG and JPEG assets resolve relative to the source directory.
fn embeds_png_images_with_document_relative_paths() {
    let directory = std::env::temp_dir().join(format!("docxers-image-test-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let image_path = directory.join("pixel.png");
    let image = image::RgbImage::from_pixel(1, 1, image::Rgb([20, 40, 60]));
    image.save(&image_path).unwrap();
    let jpeg_path = directory.join("pixel.jpg");
    image::DynamicImage::ImageRgb8(image)
        .save_with_format(&jpeg_path, image::ImageFormat::Jpeg)
        .unwrap();

    let instructions =
        parse("text start\nimage pixel.png 25 15\nimage pixel.jpg 25 15\ntext end").unwrap();
    let document = interpret_with_asset_dir(&instructions, &directory).unwrap();
    let mut bytes = Cursor::new(Vec::new());
    write_docx(&document, &mut bytes).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes.into_inner())).unwrap();

    assert!(archive.by_name("word/media/image1.png").is_ok());
    assert!(archive.by_name("word/media/image2.jpg").is_ok());
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("rIdImage1"));
    assert!(xml.contains("rIdImage2"));
    assert!(xml.contains("cx=\"900000\""));
    let mut content_types = String::new();
    archive
        .by_name("[Content_Types].xml")
        .unwrap()
        .read_to_string(&mut content_types)
        .unwrap();
    assert!(content_types.contains("Extension=\"jpg\""));

    fs::remove_file(image_path).unwrap();
    fs::remove_file(jpeg_path).unwrap();
    fs::remove_dir(directory).unwrap();
}
