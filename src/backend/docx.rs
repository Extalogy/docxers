//! Serializes the intermediate document model as WordprocessingML and DOCX.

use std::error::Error;
use std::io::{Cursor, Seek, Write};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::document::formatting::{Alignment, Formatting};
use crate::document::model::{
    Block, Document, Image, ListBlock, Paragraph, Run, RunContent, Table, TableCell,
};
use crate::parser::commands::ListKind;

const WORD_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const RELATIONSHIPS_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";
const CONTENT_TYPES_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/content-types";
const OFFICE_RELATIONSHIP_BASE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Writer specialized for building an XML part in memory.
type XmlWriter = Writer<Cursor<Vec<u8>>>;

/// Writes the main `word/document.xml` part to `output`.
///
/// The returned XML can be inspected or transformed, but a DOCX package is
/// required for Word to resolve media and relationships.
pub fn write_document_xml<W: Write>(
    document: &Document,
    mut output: W,
) -> Result<(), Box<dyn Error>> {
    output.write_all(&render_document_xml(document)?)?;
    Ok(())
}

/// Writes a complete DOCX ZIP package to `output`.
pub fn write_docx<W: Write + Seek>(document: &Document, output: W) -> Result<(), Box<dyn Error>> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut archive = ZipWriter::new(output);

    archive.start_file("[Content_Types].xml", options)?;
    archive.write_all(&render_content_types(document)?)?;
    archive.start_file("_rels/.rels", options)?;
    archive.write_all(&render_root_relationships()?)?;
    archive.start_file("word/document.xml", options)?;
    archive.write_all(&render_document_xml(document)?)?;
    archive.start_file("word/_rels/document.xml.rels", options)?;
    archive.write_all(&render_document_relationships(document)?)?;
    archive.start_file("word/styles.xml", options)?;
    archive.write_all(&render_styles()?)?;

    if has_lists(document) {
        archive.start_file("word/numbering.xml", options)?;
        archive.write_all(&render_numbering(document)?)?;
    }
    if let Some(header) = &document.header {
        archive.start_file("word/header1.xml", options)?;
        archive.write_all(&render_region(header, "w:hdr")?)?;
    }
    if let Some(footer) = &document.footer {
        archive.start_file("word/footer1.xml", options)?;
        archive.write_all(&render_region(footer, "w:ftr")?)?;
    }

    let mut image_number = 0;
    for block in &document.blocks {
        if let Block::Image(image) = block {
            image_number += 1;
            archive.start_file(
                format!("word/media/image{image_number}.{}", image.extension),
                options,
            )?;
            archive.write_all(&image.data)?;
        }
    }

    archive.finish()?;
    Ok(())
}

/// Renders the document body and final section properties as XML bytes.
fn render_document_xml(document: &Document) -> Result<Vec<u8>, quick_xml::Error> {
    let links = collect_links(document);
    let mut writer = new_writer()?;
    let mut root = BytesStart::new("w:document");
    root.push_attribute(("xmlns:w", WORD_NAMESPACE));
    root.push_attribute(("xmlns:r", OFFICE_RELATIONSHIP_BASE));
    root.push_attribute((
        "xmlns:a",
        "http://schemas.openxmlformats.org/drawingml/2006/main",
    ));
    root.push_attribute((
        "xmlns:wp",
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    ));
    root.push_attribute((
        "xmlns:pic",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    ));
    writer.write_event(Event::Start(root))?;
    writer.write_event(Event::Start(BytesStart::new("w:body")))?;

    let mut image_number = 0;
    let mut list_number = 0;
    for block in &document.blocks {
        match block {
            Block::Paragraph(paragraph) => write_paragraph(&mut writer, paragraph, &links, None)?,
            Block::Table(table) => write_table(&mut writer, table, &links)?,
            Block::List(list) => {
                list_number += 1;
                write_list(&mut writer, list, list_number, &links)?;
            }
            Block::PageBreak => write_page_break(&mut writer)?,
            Block::Image(image) => {
                image_number += 1;
                write_image_paragraph(&mut writer, image, image_number)?;
            }
        }
    }

    writer.write_event(Event::Start(BytesStart::new("w:sectPr")))?;
    if document.header.is_some() {
        write_section_reference(&mut writer, "w:headerReference", "rIdHeader")?;
    }
    if document.footer.is_some() {
        write_section_reference(&mut writer, "w:footerReference", "rIdFooter")?;
    }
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
    Ok(finish_writer(writer))
}

/// Writes a header or footer reference into the final section properties.
fn write_section_reference(
    writer: &mut XmlWriter,
    tag: &'static str,
    relationship_id: &'static str,
) -> Result<(), quick_xml::Error> {
    let mut reference = BytesStart::new(tag);
    reference.push_attribute(("w:type", "default"));
    reference.push_attribute(("r:id", relationship_id));
    writer.write_event(Event::Empty(reference))?;
    Ok(())
}

/// Serializes a paragraph's paragraph properties and ordered inline runs.
fn write_paragraph(
    writer: &mut XmlWriter,
    paragraph: &Paragraph,
    links: &[String],
    list_num_id: Option<usize>,
) -> Result<(), quick_xml::Error> {
    writer.write_event(Event::Start(BytesStart::new("w:p")))?;
    if paragraph.formatting.alignment.is_some()
        || paragraph.formatting.heading_level.is_some()
        || list_num_id.is_some()
    {
        writer.write_event(Event::Start(BytesStart::new("w:pPr")))?;
        if let Some(level) = paragraph.formatting.heading_level {
            let style_id = format!("Heading{level}");
            let mut style = BytesStart::new("w:pStyle");
            style.push_attribute(("w:val", style_id.as_str()));
            writer.write_event(Event::Empty(style))?;
        }
        if let Some(number) = list_num_id {
            writer.write_event(Event::Start(BytesStart::new("w:numPr")))?;
            let mut level = BytesStart::new("w:ilvl");
            level.push_attribute(("w:val", "0"));
            writer.write_event(Event::Empty(level))?;
            let mut id = BytesStart::new("w:numId");
            let value = number.to_string();
            id.push_attribute(("w:val", value.as_str()));
            writer.write_event(Event::Empty(id))?;
            writer.write_event(Event::End(BytesEnd::new("w:numPr")))?;
        }
        if let Some(alignment) = paragraph.formatting.alignment {
            let mut justification = BytesStart::new("w:jc");
            justification.push_attribute(("w:val", alignment_value(alignment)));
            writer.write_event(Event::Empty(justification))?;
        }
        writer.write_event(Event::End(BytesEnd::new("w:pPr")))?;
    }
    for run in &paragraph.runs {
        write_run(writer, run, links)?;
    }
    writer.write_event(Event::End(BytesEnd::new("w:p")))?;
    Ok(())
}

/// Serializes text, hyperlink, or page-field content for one run.
fn write_run(writer: &mut XmlWriter, run: &Run, links: &[String]) -> Result<(), quick_xml::Error> {
    match &run.content {
        RunContent::Text(text) => write_text_run(writer, text, &run.formatting, None),
        RunContent::Hyperlink { url, text } => {
            let link_index = links
                .iter()
                .position(|link| link == url)
                .expect("every hyperlink has a package relationship");
            let relationship_id = format!("rIdHyperlink{}", link_index + 1);
            let mut hyperlink = BytesStart::new("w:hyperlink");
            hyperlink.push_attribute(("r:id", relationship_id.as_str()));
            hyperlink.push_attribute(("w:history", "1"));
            writer.write_event(Event::Start(hyperlink))?;
            write_text_run(writer, text, &run.formatting, Some("Hyperlink"))?;
            writer.write_event(Event::End(BytesEnd::new("w:hyperlink")))?;
            Ok(())
        }
        RunContent::PageNumber => write_page_number(writer),
    }
}

/// Writes a styled text run, optionally using a character style.
fn write_text_run(
    writer: &mut XmlWriter,
    text: &str,
    formatting: &Formatting,
    style: Option<&str>,
) -> Result<(), quick_xml::Error> {
    writer.write_event(Event::Start(BytesStart::new("w:r")))?;
    if has_run_properties(formatting) || style.is_some() {
        writer.write_event(Event::Start(BytesStart::new("w:rPr")))?;
        if let Some(style) = style {
            let mut run_style = BytesStart::new("w:rStyle");
            run_style.push_attribute(("w:val", style));
            writer.write_event(Event::Empty(run_style))?;
        }
        write_run_properties(writer, formatting)?;
        writer.write_event(Event::End(BytesEnd::new("w:rPr")))?;
    }
    write_text(writer, text)?;
    writer.write_event(Event::End(BytesEnd::new("w:r")))?;
    Ok(())
}

/// Writes run-level formatting properties in WordprocessingML.
fn write_run_properties(
    writer: &mut XmlWriter,
    formatting: &Formatting,
) -> Result<(), quick_xml::Error> {
    if let Some(family) = &formatting.font_family {
        let mut fonts = BytesStart::new("w:rFonts");
        fonts.push_attribute(("w:ascii", family.as_str()));
        fonts.push_attribute(("w:hAnsi", family.as_str()));
        fonts.push_attribute(("w:eastAsia", family.as_str()));
        fonts.push_attribute(("w:cs", family.as_str()));
        writer.write_event(Event::Empty(fonts))?;
    }
    write_boolean_property(writer, "w:b", formatting.bold)?;
    write_boolean_property(writer, "w:i", formatting.italic)?;
    if let Some(color) = &formatting.color {
        let mut element = BytesStart::new("w:color");
        element.push_attribute(("w:val", color.as_str()));
        writer.write_event(Event::Empty(element))?;
    }
    if let Some(size) = formatting.font_size {
        let value = (size * 2).to_string();
        let mut element = BytesStart::new("w:sz");
        element.push_attribute(("w:val", value.as_str()));
        writer.write_event(Event::Empty(element))?;
    }
    if let Some(underline) = formatting.underline {
        let mut element = BytesStart::new("w:u");
        element.push_attribute(("w:val", if underline { "single" } else { "none" }));
        writer.write_event(Event::Empty(element))?;
    }
    match (formatting.subscript, formatting.superscript) {
        (Some(true), _) => {
            let mut element = BytesStart::new("w:vertAlign");
            element.push_attribute(("w:val", "subscript"));
            writer.write_event(Event::Empty(element))?;
        }
        (_, Some(true)) => {
            let mut element = BytesStart::new("w:vertAlign");
            element.push_attribute(("w:val", "superscript"));
            writer.write_event(Event::Empty(element))?;
        }
        (Some(false), _) | (_, Some(false)) => {
            let mut element = BytesStart::new("w:vertAlign");
            element.push_attribute(("w:val", "baseline"));
            writer.write_event(Event::Empty(element))?;
        }
        _ => {}
    }
    Ok(())
}

/// Writes an enabled or explicitly disabled Word boolean property.
fn write_boolean_property(
    writer: &mut XmlWriter,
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

/// Writes escaped text while preserving intentional interior whitespace.
fn write_text(writer: &mut XmlWriter, text: &str) -> Result<(), quick_xml::Error> {
    let mut element = BytesStart::new("w:t");
    element.push_attribute(("xml:space", "preserve"));
    writer.write_event(Event::Start(element))?;
    writer.write_event(Event::Text(BytesText::new(text)))?;
    writer.write_event(Event::End(BytesEnd::new("w:t")))?;
    Ok(())
}

/// Writes a dynamic Word page-number field.
fn write_page_number(writer: &mut XmlWriter) -> Result<(), quick_xml::Error> {
    let mut field = BytesStart::new("w:fldSimple");
    field.push_attribute(("w:instr", " PAGE "));
    writer.write_event(Event::Start(field))?;
    write_text_run(writer, "1", &Formatting::default(), None)?;
    writer.write_event(Event::End(BytesEnd::new("w:fldSimple")))?;
    Ok(())
}

/// Writes a paragraph containing a manual page break.
fn write_page_break(writer: &mut XmlWriter) -> Result<(), quick_xml::Error> {
    writer.write_event(Event::Start(BytesStart::new("w:p")))?;
    writer.write_event(Event::Start(BytesStart::new("w:r")))?;
    let mut page_break = BytesStart::new("w:br");
    page_break.push_attribute(("w:type", "page"));
    writer.write_event(Event::Empty(page_break))?;
    writer.write_event(Event::End(BytesEnd::new("w:r")))?;
    writer.write_event(Event::End(BytesEnd::new("w:p")))?;
    Ok(())
}

/// Writes every item with the selected numbering instance.
fn write_list(
    writer: &mut XmlWriter,
    list: &ListBlock,
    number: usize,
    links: &[String],
) -> Result<(), quick_xml::Error> {
    for item in &list.items {
        write_paragraph(writer, item, links, Some(number))?;
    }
    Ok(())
}

/// Writes table properties and rows.
fn write_table(
    writer: &mut XmlWriter,
    table: &Table,
    links: &[String],
) -> Result<(), quick_xml::Error> {
    writer.write_event(Event::Start(BytesStart::new("w:tbl")))?;
    writer.write_event(Event::Start(BytesStart::new("w:tblPr")))?;
    let mut width = BytesStart::new("w:tblW");
    width.push_attribute(("w:w", "0"));
    width.push_attribute(("w:type", "auto"));
    writer.write_event(Event::Empty(width))?;
    writer.write_event(Event::Start(BytesStart::new("w:tblBorders")))?;
    for edge in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        let tag = format!("w:{edge}");
        let mut border = BytesStart::new(tag.as_str());
        border.push_attribute(("w:val", "single"));
        border.push_attribute(("w:sz", "4"));
        border.push_attribute(("w:space", "0"));
        border.push_attribute(("w:color", "auto"));
        writer.write_event(Event::Empty(border))?;
    }
    writer.write_event(Event::End(BytesEnd::new("w:tblBorders")))?;
    writer.write_event(Event::End(BytesEnd::new("w:tblPr")))?;
    for row in &table.rows {
        writer.write_event(Event::Start(BytesStart::new("w:tr")))?;
        for cell in &row.cells {
            write_table_cell(writer, cell, links)?;
        }
        writer.write_event(Event::End(BytesEnd::new("w:tr")))?;
    }
    writer.write_event(Event::End(BytesEnd::new("w:tbl")))?;
    Ok(())
}

/// Writes a table cell and its single text paragraph.
fn write_table_cell(
    writer: &mut XmlWriter,
    cell: &TableCell,
    links: &[String],
) -> Result<(), quick_xml::Error> {
    writer.write_event(Event::Start(BytesStart::new("w:tc")))?;
    writer.write_event(Event::Start(BytesStart::new("w:tcPr")))?;
    let mut width = BytesStart::new("w:tcW");
    width.push_attribute(("w:w", "0"));
    width.push_attribute(("w:type", "auto"));
    writer.write_event(Event::Empty(width))?;
    writer.write_event(Event::End(BytesEnd::new("w:tcPr")))?;
    let paragraph = Paragraph {
        runs: vec![Run {
            content: RunContent::Text(cell.text.clone()),
            formatting: cell.formatting.clone(),
        }],
        formatting: cell.formatting.clone(),
    };
    write_paragraph(writer, &paragraph, links, None)?;
    writer.write_event(Event::End(BytesEnd::new("w:tc")))?;
    Ok(())
}

/// Writes an inline DrawingML picture and its relationship reference.
fn write_image_paragraph(
    writer: &mut XmlWriter,
    image: &Image,
    number: usize,
) -> Result<(), quick_xml::Error> {
    let name = format!("image{number}.{}", image.extension);
    let width = image.width_emu.to_string();
    let height = image.height_emu.to_string();
    let image_id = number.to_string();
    let relationship_id = format!("rIdImage{number}");
    writer.write_event(Event::Start(BytesStart::new("w:p")))?;
    writer.write_event(Event::Start(BytesStart::new("w:r")))?;
    writer.write_event(Event::Start(BytesStart::new("w:drawing")))?;

    let mut inline = BytesStart::new("wp:inline");
    for attr in ["distT", "distB", "distL", "distR"] {
        inline.push_attribute((attr, "0"));
    }
    writer.write_event(Event::Start(inline))?;
    let mut extent = BytesStart::new("wp:extent");
    extent.push_attribute(("cx", width.as_str()));
    extent.push_attribute(("cy", height.as_str()));
    writer.write_event(Event::Empty(extent))?;
    let mut doc_properties = BytesStart::new("wp:docPr");
    doc_properties.push_attribute(("id", image_id.as_str()));
    doc_properties.push_attribute(("name", name.as_str()));
    writer.write_event(Event::Empty(doc_properties))?;
    writer.write_event(Event::Start(BytesStart::new("wp:cNvGraphicFramePr")))?;
    let mut locks = BytesStart::new("a:graphicFrameLocks");
    locks.push_attribute(("noChangeAspect", "1"));
    writer.write_event(Event::Empty(locks))?;
    writer.write_event(Event::End(BytesEnd::new("wp:cNvGraphicFramePr")))?;

    writer.write_event(Event::Start(BytesStart::new("a:graphic")))?;
    let mut graphic_data = BytesStart::new("a:graphicData");
    graphic_data.push_attribute((
        "uri",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    ));
    writer.write_event(Event::Start(graphic_data))?;
    writer.write_event(Event::Start(BytesStart::new("pic:pic")))?;
    writer.write_event(Event::Start(BytesStart::new("pic:nvPicPr")))?;
    let mut non_visual = BytesStart::new("pic:cNvPr");
    non_visual.push_attribute(("id", "0"));
    non_visual.push_attribute(("name", name.as_str()));
    writer.write_event(Event::Empty(non_visual))?;
    writer.write_event(Event::Start(BytesStart::new("pic:cNvPicPr")))?;
    let mut picture_locks = BytesStart::new("a:picLocks");
    picture_locks.push_attribute(("noChangeAspect", "1"));
    writer.write_event(Event::Empty(picture_locks))?;
    writer.write_event(Event::End(BytesEnd::new("pic:cNvPicPr")))?;
    writer.write_event(Event::End(BytesEnd::new("pic:nvPicPr")))?;
    writer.write_event(Event::Start(BytesStart::new("pic:blipFill")))?;
    let mut blip = BytesStart::new("a:blip");
    blip.push_attribute(("r:embed", relationship_id.as_str()));
    writer.write_event(Event::Empty(blip))?;
    writer.write_event(Event::Start(BytesStart::new("a:stretch")))?;
    writer.write_event(Event::Empty(BytesStart::new("a:fillRect")))?;
    writer.write_event(Event::End(BytesEnd::new("a:stretch")))?;
    writer.write_event(Event::End(BytesEnd::new("pic:blipFill")))?;
    writer.write_event(Event::Start(BytesStart::new("pic:spPr")))?;
    writer.write_event(Event::Start(BytesStart::new("a:xfrm")))?;
    let mut offset = BytesStart::new("a:off");
    offset.push_attribute(("x", "0"));
    offset.push_attribute(("y", "0"));
    writer.write_event(Event::Empty(offset))?;
    let mut shape_extent = BytesStart::new("a:ext");
    shape_extent.push_attribute(("cx", width.as_str()));
    shape_extent.push_attribute(("cy", height.as_str()));
    writer.write_event(Event::Empty(shape_extent))?;
    writer.write_event(Event::End(BytesEnd::new("a:xfrm")))?;
    let mut geometry = BytesStart::new("a:prstGeom");
    geometry.push_attribute(("prst", "rect"));
    writer.write_event(Event::Start(geometry))?;
    writer.write_event(Event::Empty(BytesStart::new("a:avLst")))?;
    writer.write_event(Event::End(BytesEnd::new("a:prstGeom")))?;
    writer.write_event(Event::End(BytesEnd::new("pic:spPr")))?;
    writer.write_event(Event::End(BytesEnd::new("pic:pic")))?;
    writer.write_event(Event::End(BytesEnd::new("a:graphicData")))?;
    writer.write_event(Event::End(BytesEnd::new("a:graphic")))?;
    writer.write_event(Event::End(BytesEnd::new("wp:inline")))?;
    writer.write_event(Event::End(BytesEnd::new("w:drawing")))?;
    writer.write_event(Event::End(BytesEnd::new("w:r")))?;
    writer.write_event(Event::End(BytesEnd::new("w:p")))?;
    Ok(())
}

/// Renders header or footer paragraphs under the requested WML root.
fn render_region(
    paragraphs: &[Paragraph],
    root_name: &'static str,
) -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = new_writer()?;
    let mut root = BytesStart::new(root_name);
    root.push_attribute(("xmlns:w", WORD_NAMESPACE));
    writer.write_event(Event::Start(root))?;
    for paragraph in paragraphs {
        write_paragraph(&mut writer, paragraph, &[], None)?;
    }
    writer.write_event(Event::End(BytesEnd::new(root_name)))?;
    Ok(finish_writer(writer))
}

/// Renders default text styles, six heading styles, and hyperlink style.
fn render_styles() -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = new_writer()?;
    let mut root = BytesStart::new("w:styles");
    root.push_attribute(("xmlns:w", WORD_NAMESPACE));
    writer.write_event(Event::Start(root))?;

    writer.write_event(Event::Start(BytesStart::new("w:docDefaults")))?;
    writer.write_event(Event::Start(BytesStart::new("w:rPrDefault")))?;
    writer.write_event(Event::Start(BytesStart::new("w:rPr")))?;
    let mut fonts = BytesStart::new("w:rFonts");
    fonts.push_attribute(("w:ascii", "Calibri"));
    fonts.push_attribute(("w:hAnsi", "Calibri"));
    writer.write_event(Event::Empty(fonts))?;
    let mut size = BytesStart::new("w:sz");
    size.push_attribute(("w:val", "22"));
    writer.write_event(Event::Empty(size))?;
    writer.write_event(Event::End(BytesEnd::new("w:rPr")))?;
    writer.write_event(Event::End(BytesEnd::new("w:rPrDefault")))?;
    writer.write_event(Event::End(BytesEnd::new("w:docDefaults")))?;

    write_paragraph_style(&mut writer, "Normal", "Normal", None)?;
    for level in 1..=6 {
        write_paragraph_style(
            &mut writer,
            &format!("Heading{level}"),
            &format!("heading {level}"),
            Some(level - 1),
        )?;
    }
    let mut default_font = BytesStart::new("w:style");
    default_font.push_attribute(("w:type", "character"));
    default_font.push_attribute(("w:default", "1"));
    default_font.push_attribute(("w:styleId", "DefaultParagraphFont"));
    writer.write_event(Event::Start(default_font))?;
    let mut default_font_name = BytesStart::new("w:name");
    default_font_name.push_attribute(("w:val", "Default Paragraph Font"));
    writer.write_event(Event::Empty(default_font_name))?;
    let mut priority = BytesStart::new("w:uiPriority");
    priority.push_attribute(("w:val", "99"));
    writer.write_event(Event::Empty(priority))?;
    writer.write_event(Event::Empty(BytesStart::new("w:semiHidden")))?;
    writer.write_event(Event::Empty(BytesStart::new("w:unhideWhenUsed")))?;
    writer.write_event(Event::End(BytesEnd::new("w:style")))?;
    let mut hyperlink_style = BytesStart::new("w:style");
    hyperlink_style.push_attribute(("w:type", "character"));
    hyperlink_style.push_attribute(("w:styleId", "Hyperlink"));
    writer.write_event(Event::Start(hyperlink_style))?;
    let mut hyperlink_name = BytesStart::new("w:name");
    hyperlink_name.push_attribute(("w:val", "Hyperlink"));
    writer.write_event(Event::Empty(hyperlink_name))?;
    let mut based_on = BytesStart::new("w:basedOn");
    based_on.push_attribute(("w:val", "DefaultParagraphFont"));
    writer.write_event(Event::Empty(based_on))?;
    writer.write_event(Event::Start(BytesStart::new("w:rPr")))?;
    let mut hyperlink_color = BytesStart::new("w:color");
    hyperlink_color.push_attribute(("w:val", "0563C1"));
    writer.write_event(Event::Empty(hyperlink_color))?;
    let mut hyperlink_underline = BytesStart::new("w:u");
    hyperlink_underline.push_attribute(("w:val", "single"));
    writer.write_event(Event::Empty(hyperlink_underline))?;
    writer.write_event(Event::End(BytesEnd::new("w:rPr")))?;
    writer.write_event(Event::End(BytesEnd::new("w:style")))?;
    writer.write_event(Event::End(BytesEnd::new("w:styles")))?;
    Ok(finish_writer(writer))
}

/// Writes one built-in paragraph style and optional heading outline level.
fn write_paragraph_style(
    writer: &mut XmlWriter,
    style_id: &str,
    display_name: &str,
    outline_level: Option<u8>,
) -> Result<(), quick_xml::Error> {
    let mut style = BytesStart::new("w:style");
    style.push_attribute(("w:type", "paragraph"));
    style.push_attribute(("w:styleId", style_id));
    if style_id == "Normal" {
        style.push_attribute(("w:default", "1"));
    }
    writer.write_event(Event::Start(style))?;
    let mut name = BytesStart::new("w:name");
    name.push_attribute(("w:val", display_name));
    writer.write_event(Event::Empty(name))?;
    if style_id != "Normal" {
        let mut based_on = BytesStart::new("w:basedOn");
        based_on.push_attribute(("w:val", "Normal"));
        writer.write_event(Event::Empty(based_on))?;
        let mut next = BytesStart::new("w:next");
        next.push_attribute(("w:val", "Normal"));
        writer.write_event(Event::Empty(next))?;
        writer.write_event(Event::Empty(BytesStart::new("w:qFormat")))?;
        writer.write_event(Event::Start(BytesStart::new("w:pPr")))?;
        let mut outline = BytesStart::new("w:outlineLvl");
        let outline_value = outline_level
            .expect("heading styles have a level")
            .to_string();
        outline.push_attribute(("w:val", outline_value.as_str()));
        writer.write_event(Event::Empty(outline))?;
        writer.write_event(Event::End(BytesEnd::new("w:pPr")))?;
        writer.write_event(Event::Start(BytesStart::new("w:rPr")))?;
        writer.write_event(Event::Empty(BytesStart::new("w:b")))?;
        let half_points = match outline_level {
            Some(0) => "32",
            Some(1) => "28",
            Some(2) => "26",
            Some(3) => "24",
            Some(4) => "22",
            _ => "20",
        };
        let mut size = BytesStart::new("w:sz");
        size.push_attribute(("w:val", half_points));
        writer.write_event(Event::Empty(size))?;
        writer.write_event(Event::End(BytesEnd::new("w:rPr")))?;
    }
    writer.write_event(Event::End(BytesEnd::new("w:style")))?;
    Ok(())
}

/// Renders numbering definitions and instances used by document lists.
fn render_numbering(document: &Document) -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = new_writer()?;
    let mut root = BytesStart::new("w:numbering");
    root.push_attribute(("xmlns:w", WORD_NAMESPACE));
    writer.write_event(Event::Start(root))?;
    write_abstract_numbering(&mut writer, 0, ListKind::Bulleted)?;
    write_abstract_numbering(&mut writer, 1, ListKind::Numbered)?;
    let mut num_id = 0;
    for block in &document.blocks {
        if let Block::List(list) = block {
            num_id += 1;
            let mut number = BytesStart::new("w:num");
            let num_id_text = num_id.to_string();
            number.push_attribute(("w:numId", num_id_text.as_str()));
            writer.write_event(Event::Start(number))?;
            let mut abstract_id = BytesStart::new("w:abstractNumId");
            abstract_id.push_attribute((
                "w:val",
                if list.kind == ListKind::Bulleted {
                    "0"
                } else {
                    "1"
                },
            ));
            writer.write_event(Event::Empty(abstract_id))?;
            writer.write_event(Event::End(BytesEnd::new("w:num")))?;
        }
    }
    writer.write_event(Event::End(BytesEnd::new("w:numbering")))?;
    Ok(finish_writer(writer))
}

/// Writes a single-level bullet or decimal numbering definition.
fn write_abstract_numbering(
    writer: &mut XmlWriter,
    abstract_id: u8,
    kind: ListKind,
) -> Result<(), quick_xml::Error> {
    let mut abstract_num = BytesStart::new("w:abstractNum");
    let abstract_id_text = abstract_id.to_string();
    abstract_num.push_attribute(("w:abstractNumId", abstract_id_text.as_str()));
    writer.write_event(Event::Start(abstract_num))?;
    let mut multi_level = BytesStart::new("w:multiLevelType");
    multi_level.push_attribute(("w:val", "singleLevel"));
    writer.write_event(Event::Empty(multi_level))?;
    let mut level = BytesStart::new("w:lvl");
    level.push_attribute(("w:ilvl", "0"));
    writer.write_event(Event::Start(level))?;
    let mut start = BytesStart::new("w:start");
    start.push_attribute(("w:val", "1"));
    writer.write_event(Event::Empty(start))?;
    let mut format = BytesStart::new("w:numFmt");
    format.push_attribute((
        "w:val",
        if kind == ListKind::Bulleted {
            "bullet"
        } else {
            "decimal"
        },
    ));
    writer.write_event(Event::Empty(format))?;
    let mut text = BytesStart::new("w:lvlText");
    text.push_attribute((
        "w:val",
        if kind == ListKind::Bulleted {
            "•"
        } else {
            "%1."
        },
    ));
    writer.write_event(Event::Empty(text))?;
    let mut justification = BytesStart::new("w:lvlJc");
    justification.push_attribute(("w:val", "left"));
    writer.write_event(Event::Empty(justification))?;
    writer.write_event(Event::Start(BytesStart::new("w:pPr")))?;
    writer.write_event(Event::Start(BytesStart::new("w:tabs")))?;
    let mut tab = BytesStart::new("w:tab");
    tab.push_attribute(("w:val", "num"));
    tab.push_attribute(("w:pos", "720"));
    writer.write_event(Event::Empty(tab))?;
    writer.write_event(Event::End(BytesEnd::new("w:tabs")))?;
    let mut indentation = BytesStart::new("w:ind");
    indentation.push_attribute(("w:left", "720"));
    indentation.push_attribute(("w:hanging", "360"));
    writer.write_event(Event::Empty(indentation))?;
    writer.write_event(Event::End(BytesEnd::new("w:pPr")))?;
    writer.write_event(Event::End(BytesEnd::new("w:lvl")))?;
    writer.write_event(Event::End(BytesEnd::new("w:abstractNum")))?;
    Ok(())
}

/// Renders relationships used by the document body and linked package parts.
fn render_document_relationships(document: &Document) -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = new_writer()?;
    let mut root = BytesStart::new("Relationships");
    root.push_attribute(("xmlns", RELATIONSHIPS_NAMESPACE));
    writer.write_event(Event::Start(root))?;
    write_relationship(
        &mut writer,
        "rIdStyles",
        &format!("{OFFICE_RELATIONSHIP_BASE}/styles"),
        "styles.xml",
        false,
    )?;
    if has_lists(document) {
        write_relationship(
            &mut writer,
            "rIdNumbering",
            &format!("{OFFICE_RELATIONSHIP_BASE}/numbering"),
            "numbering.xml",
            false,
        )?;
    }
    if document.header.is_some() {
        write_relationship(
            &mut writer,
            "rIdHeader",
            &format!("{OFFICE_RELATIONSHIP_BASE}/header"),
            "header1.xml",
            false,
        )?;
    }
    if document.footer.is_some() {
        write_relationship(
            &mut writer,
            "rIdFooter",
            &format!("{OFFICE_RELATIONSHIP_BASE}/footer"),
            "footer1.xml",
            false,
        )?;
    }
    let links = collect_links(document);
    for (index, url) in links.iter().enumerate() {
        write_relationship(
            &mut writer,
            &format!("rIdHyperlink{}", index + 1),
            &format!("{OFFICE_RELATIONSHIP_BASE}/hyperlink"),
            url,
            true,
        )?;
    }
    let mut image_number = 0;
    for block in &document.blocks {
        if let Block::Image(image) = block {
            image_number += 1;
            write_relationship(
                &mut writer,
                &format!("rIdImage{image_number}"),
                &format!("{OFFICE_RELATIONSHIP_BASE}/image"),
                &format!("media/image{image_number}.{}", image.extension),
                false,
            )?;
        }
    }
    writer.write_event(Event::End(BytesEnd::new("Relationships")))?;
    Ok(finish_writer(writer))
}

/// Writes a package relationship with an optional external target.
fn write_relationship(
    writer: &mut XmlWriter,
    id: &str,
    relation_type: &str,
    target: &str,
    external: bool,
) -> Result<(), quick_xml::Error> {
    let mut relationship = BytesStart::new("Relationship");
    relationship.push_attribute(("Id", id));
    relationship.push_attribute(("Type", relation_type));
    relationship.push_attribute(("Target", target));
    if external {
        relationship.push_attribute(("TargetMode", "External"));
    }
    writer.write_event(Event::Empty(relationship))?;
    Ok(())
}

/// Renders the package-level relationship to the main document part.
fn render_root_relationships() -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = new_writer()?;
    let mut root = BytesStart::new("Relationships");
    root.push_attribute(("xmlns", RELATIONSHIPS_NAMESPACE));
    writer.write_event(Event::Start(root))?;
    write_relationship(
        &mut writer,
        "rId1",
        &format!("{OFFICE_RELATIONSHIP_BASE}/officeDocument"),
        "word/document.xml",
        false,
    )?;
    writer.write_event(Event::End(BytesEnd::new("Relationships")))?;
    Ok(finish_writer(writer))
}

/// Renders MIME content-type declarations for all package parts.
fn render_content_types(document: &Document) -> Result<Vec<u8>, quick_xml::Error> {
    let mut writer = new_writer()?;
    let mut root = BytesStart::new("Types");
    root.push_attribute(("xmlns", CONTENT_TYPES_NAMESPACE));
    writer.write_event(Event::Start(root))?;
    write_content_type_default(
        &mut writer,
        "rels",
        "application/vnd.openxmlformats-package.relationships+xml",
    )?;
    write_content_type_default(&mut writer, "xml", "application/xml")?;
    if document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Image(image) if image.extension == "png"))
    {
        write_content_type_default(&mut writer, "png", "image/png")?;
    }
    if document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Image(image) if image.extension == "jpg"))
    {
        write_content_type_default(&mut writer, "jpg", "image/jpeg")?;
    }
    write_content_type_override(
        &mut writer,
        "/word/document.xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
    )?;
    write_content_type_override(
        &mut writer,
        "/word/styles.xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml",
    )?;
    if has_lists(document) {
        write_content_type_override(
            &mut writer,
            "/word/numbering.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
        )?;
    }
    if document.header.is_some() {
        write_content_type_override(
            &mut writer,
            "/word/header1.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml",
        )?;
    }
    if document.footer.is_some() {
        write_content_type_override(
            &mut writer,
            "/word/footer1.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml",
        )?;
    }
    writer.write_event(Event::End(BytesEnd::new("Types")))?;
    Ok(finish_writer(writer))
}

/// Writes a package-wide extension-to-content-type mapping.
fn write_content_type_default(
    writer: &mut XmlWriter,
    extension: &str,
    content_type: &str,
) -> Result<(), quick_xml::Error> {
    let mut default = BytesStart::new("Default");
    default.push_attribute(("Extension", extension));
    default.push_attribute(("ContentType", content_type));
    writer.write_event(Event::Empty(default))?;
    Ok(())
}

/// Writes a content-type declaration for one named package part.
fn write_content_type_override(
    writer: &mut XmlWriter,
    part_name: &str,
    content_type: &str,
) -> Result<(), quick_xml::Error> {
    let mut override_element = BytesStart::new("Override");
    override_element.push_attribute(("PartName", part_name));
    override_element.push_attribute(("ContentType", content_type));
    writer.write_event(Event::Empty(override_element))?;
    Ok(())
}

/// Collects distinct external hyperlink targets in document order.
fn collect_links(document: &Document) -> Vec<String> {
    let mut links = Vec::new();
    for block in &document.blocks {
        if let Block::Paragraph(paragraph) = block {
            collect_paragraph_links(paragraph, &mut links);
        } else if let Block::List(list) = block {
            for item in &list.items {
                collect_paragraph_links(item, &mut links);
            }
        }
    }
    links
}

/// Adds unique hyperlink targets found in a paragraph.
fn collect_paragraph_links(paragraph: &Paragraph, links: &mut Vec<String>) {
    for run in &paragraph.runs {
        if let RunContent::Hyperlink { url, .. } = &run.content
            && !links.contains(url)
        {
            links.push(url.clone());
        }
    }
}

/// Returns whether numbering definitions are required.
fn has_lists(document: &Document) -> bool {
    document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::List(_)))
}

/// Returns whether run properties should be emitted for this format.
fn has_run_properties(formatting: &Formatting) -> bool {
    formatting.font_size.is_some()
        || formatting.font_family.is_some()
        || formatting.bold.is_some()
        || formatting.italic.is_some()
        || formatting.underline.is_some()
        || formatting.subscript.is_some()
        || formatting.superscript.is_some()
        || formatting.color.is_some()
}

/// Maps document alignment to its WordprocessingML value.
fn alignment_value(alignment: Alignment) -> &'static str {
    match alignment {
        Alignment::Left => "left",
        Alignment::Center => "center",
        Alignment::Right => "right",
        Alignment::Justify => "both",
    }
}

/// Creates an XML writer initialized with the XML declaration.
fn new_writer() -> Result<XmlWriter, quick_xml::Error> {
    let mut writer = Writer::new(Cursor::new(Vec::new()));
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    Ok(writer)
}

/// Extracts the completed XML bytes from a writer.
fn finish_writer(writer: XmlWriter) -> Vec<u8> {
    writer.into_inner().into_inner()
}
