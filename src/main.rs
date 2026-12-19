//! Command-line entry point for docxers.

use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use clap::Parser;
use docxers::backend::docx::{write_document_xml, write_docx};
use docxers::{interpret_with_asset_dir, parse};

/// Parsed command-line options.
#[derive(Debug, Parser)]
#[command(
    name = "docxers",
    version,
    about = "Convert text instructions into a DOCX document"
)]
struct Cli {
    /// Path to the source text file.
    source: PathBuf,
    /// Optional DOCX or XML output path.
    output: Option<PathBuf>,
    /// Write standalone document XML rather than a DOCX archive.
    #[arg(long)]
    xml: bool,
}

/// Runs the command-line application and reports failures to stderr.
fn main() {
    if let Err(error) = run() {
        eprintln!("docxers: {error}");
        std::process::exit(1);
    }
}

/// Parses the source file, interprets it, and writes the selected output.
fn run() -> Result<(), Box<dyn Error>> {
    let args = std::env::args_os().enumerate().map(|(index, arg)| {
        if index > 0 && arg == "-xml" {
            OsString::from("--xml")
        } else {
            arg
        }
    });
    let cli = Cli::parse_from(args);
    let source = fs::read_to_string(&cli.source)?;
    let instructions = parse(&source)?;
    let asset_dir = cli
        .source
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    let document = interpret_with_asset_dir(&instructions, asset_dir)?;

    let output = cli.output.unwrap_or_else(|| {
        let mut path = cli.source.clone();
        path.set_file_name(&document.filename);
        path
    });
    let output = with_extension(output, if cli.xml { "xml" } else { "docx" });

    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }

    if cli.xml {
        let mut file = fs::File::create(output)?;
        write_document_xml(&document, &mut file)?;
    } else {
        let mut file = fs::File::create(output)?;
        write_docx(&document, &mut file)?;
    }
    Ok(())
}

/// Adds the default extension only when the output path has none.
fn with_extension(mut path: PathBuf, extension: &str) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(extension);
    }
    path
}
