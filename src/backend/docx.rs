use std::error::Error;
use std::io::{Cursor, Seek, Write};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::document::formatting::{Alignment, Formatting};
use crate::document::model::{Document, Paragraph, Run};

const WORD_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const RELATIONSHIPS_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";
const CONTENT_TYPES_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/content-types";

pub fn write_document_xml<W: Write>(
    document: &Document,
    mut output: W,
) -> Result<(), Box<dyn Error>> {
    output.write_all(&render_document_xml(document)?)?;
    Ok(())
}

pub fn write_docx<W: Write + Seek>(document: &Document, output: W) -> Result<(), Box<dyn Error>> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut archive = ZipWriter::new(output);

    archive.start_file("[Content_Types].xml", options)?;
    archive.write_all(&render_content_types()?)?;
    archive.start_file("_rels/.rels", options)?;
    archive.write_all(&render_relationships()?)?;
    archive.start_file("word/document.xml", options)?;
    archive.write_all(&render_document_xml(document)?)?;
    archive.finish()?;
    Ok(())
}

fn render_document_xml(document: &Document) -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = Writer::new(Cursor::new(Vec::new()));
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;

    let mut root = BytesStart::new("w:document");
    root.push_attribute(("xmlns:w", WORD_NAMESPACE));
    writer.write_event(Event::Start(root))?;
    writer.write_event(Event::Start(BytesStart::new("w:body")))?;

    for paragraph in &document.paragraphs {
        write_paragraph(&mut writer, paragraph)?;
    }

    writer.write_event(Event::Start(BytesStart::new("w:sectPr")))?;
    let mut page_size = BytesStart::new("w:pgSz");
    page_size.push_attribute(("w:w", "12240"));
    page_size.push_attribute(("w:h", "15840"));
    writer.write_event(Event::Empty(page_size))?;
    let mut margins = BytesStart::new("w:pgMar");
    margins.push_attribute(("w:top", "1440"));
    margins.push_attribute(("w:right", "1440"));
    margins.push_attribute(("w:bottom", "1440"));
    margins.push_attribute(("w:left", "1440"));
    margins.push_attribute(("w:header", "720"));
    margins.push_attribute(("w:footer", "720"));
    margins.push_attribute(("w:gutter", "0"));
    writer.write_event(Event::Empty(margins))?;
    writer.write_event(Event::End(BytesEnd::new("w:sectPr")))?;
    writer.write_event(Event::End(BytesEnd::new("w:body")))?;
    writer.write_event(Event::End(BytesEnd::new("w:document")))?;
    Ok(writer.into_inner().into_inner())
}

fn write_paragraph(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    paragraph: &Paragraph,
) -> Result<(), quick_xml::Error> {
    writer.write_event(Event::Start(BytesStart::new("w:p")))?;
    if let Some(alignment) = paragraph.formatting.alignment {
        writer.write_event(Event::Start(BytesStart::new("w:pPr")))?;
        let mut justification = BytesStart::new("w:jc");
        justification.push_attribute(("w:val", alignment_value(alignment)));
        writer.write_event(Event::Empty(justification))?;
        writer.write_event(Event::End(BytesEnd::new("w:pPr")))?;
    }
    for run in &paragraph.runs {
        write_run(writer, run)?;
    }
    writer.write_event(Event::End(BytesEnd::new("w:p")))?;
    Ok(())
}

fn write_run(writer: &mut Writer<Cursor<Vec<u8>>>, run: &Run) -> Result<(), quick_xml::Error> {
    writer.write_event(Event::Start(BytesStart::new("w:r")))?;
    if has_run_properties(&run.formatting) {
        writer.write_event(Event::Start(BytesStart::new("w:rPr")))?;
        write_boolean_property(writer, "w:b", run.formatting.bold)?;
        write_boolean_property(writer, "w:i", run.formatting.italic)?;
        if let Some(underline) = run.formatting.underline {
            let mut element = BytesStart::new("w:u");
            element.push_attribute(("w:val", if underline { "single" } else { "none" }));
            writer.write_event(Event::Empty(element))?;
        }
        if let Some(size) = run.formatting.font_size {
            let value = (size * 2).to_string();
            let mut element = BytesStart::new("w:sz");
            element.push_attribute(("w:val", value.as_str()));
            writer.write_event(Event::Empty(element))?;
        }
        if let Some(color) = &run.formatting.color {
            let mut element = BytesStart::new("w:color");
            element.push_attribute(("w:val", color.as_str()));
            writer.write_event(Event::Empty(element))?;
        }
        writer.write_event(Event::End(BytesEnd::new("w:rPr")))?;
    }
    let mut text = BytesStart::new("w:t");
    text.push_attribute(("xml:space", "preserve"));
    writer.write_event(Event::Start(text))?;
    writer.write_event(Event::Text(BytesText::new(&run.text)))?;
    writer.write_event(Event::End(BytesEnd::new("w:t")))?;
    writer.write_event(Event::End(BytesEnd::new("w:r")))?;
    Ok(())
}

fn write_boolean_property(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    tag: &'static str,
    value: Option<bool>,
) -> Result<(), quick_xml::Error> {
    if let Some(value) = value {
        let mut element = BytesStart::new(tag);
        if !value {
            element.push_attribute(("w:val", "0"));
        }
        writer.write_event(Event::Empty(element))?;
    }
    Ok(())
}

fn has_run_properties(formatting: &Formatting) -> bool {
    formatting.font_size.is_some()
        || formatting.bold.is_some()
        || formatting.italic.is_some()
        || formatting.underline.is_some()
        || formatting.color.is_some()
}

fn alignment_value(alignment: Alignment) -> &'static str {
    match alignment {
        Alignment::Left => "left",
        Alignment::Center => "center",
        Alignment::Right => "right",
        Alignment::Justify => "both",
    }
}

fn render_content_types() -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = Writer::new(Cursor::new(Vec::new()));
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    let mut root = BytesStart::new("Types");
    root.push_attribute(("xmlns", CONTENT_TYPES_NAMESPACE));
    writer.write_event(Event::Start(root))?;

    let mut relationships = BytesStart::new("Default");
    relationships.push_attribute(("Extension", "rels"));
    relationships.push_attribute((
        "ContentType",
        "application/vnd.openxmlformats-package.relationships+xml",
    ));
    writer.write_event(Event::Empty(relationships))?;
    let mut xml = BytesStart::new("Default");
    xml.push_attribute(("Extension", "xml"));
    xml.push_attribute(("ContentType", "application/xml"));
    writer.write_event(Event::Empty(xml))?;
    let mut document = BytesStart::new("Override");
    document.push_attribute(("PartName", "/word/document.xml"));
    document.push_attribute((
        "ContentType",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
    ));
    writer.write_event(Event::Empty(document))?;

    writer.write_event(Event::End(BytesEnd::new("Types")))?;
    Ok(writer.into_inner().into_inner())
}

fn render_relationships() -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = Writer::new(Cursor::new(Vec::new()));
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    let mut root = BytesStart::new("Relationships");
    root.push_attribute(("xmlns", RELATIONSHIPS_NAMESPACE));
    writer.write_event(Event::Start(root))?;
    let mut document = BytesStart::new("Relationship");
    document.push_attribute(("Id", "rId1"));
    document.push_attribute((
        "Type",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
    ));
    document.push_attribute(("Target", "word/document.xml"));
    writer.write_event(Event::Empty(document))?;
    writer.write_event(Event::End(BytesEnd::new("Relationships")))?;
    Ok(writer.into_inner().into_inner())
}
