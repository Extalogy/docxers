# docxers

`docxers` is a Rust library and command-line application that turns a
line-oriented text file into a Microsoft Word `.docx` document. It parses a
small human-readable language into an intermediate document model, then writes
WordprocessingML (WML) and packages it as a DOCX ZIP archive. The DOCX writer
uses `quick-xml`; it does not depend on `docx-rs`.

## Features

- Paragraph alignment, headings, font family, font size, bold, italic,
  underline, subscript, superscript, and color
- Reusable formatting packs and persistent styles
- Bulleted and numbered lists
- Tables and page breaks
- HTTP(S) hyperlinks
- Embedded PNG and JPEG images
- Default headers, footers, and dynamic page numbers
- Standalone `word/document.xml` output for inspection
- A documented Rust API for parsing, interpreting, and writing documents

## Installation
# Rust
```sh
git clone https://github.com/Extalogy/docxers.git
cd docxers
cargo build
```

Or if you want to build and put docxers into your window `PATH`:
# Windows PowerShell

```powershell
.\scripts\build.ps1
```

This builds `target\release\docxers.exe`, installs it under
`%LOCALAPPDATA%\Programs\docxers`, and adds that directory to the user PATH.

# Linux or WSL

```bash
bash ./scripts/build.sh
```

This builds `target/release/docxers`, installs it to `~/.local/bin`, and adds
that directory to the Bash, Zsh, or profile startup file. Restart the terminal
or source the startup file for PATH changes to take effect in new shells. To
use the executable in the current shell:

```bash
export PATH="$HOME/.local/bin:$PATH"
```
## Command-line usage

```text
docxers <source.txt> [output-path] [-xml]
```

- `source.txt`: required input file.
- `output-path`: optional destination. If omitted, the `filename` command is
  used, or `output` if the source has no `filename` command.
- `-xml` or `--xml`: write only the main `word/document.xml` part instead of
  creating a DOCX archive. Related media, headers, and package relationships
  are not included in this standalone XML file.

If the output path has no extension, `.docx` is added, or `.xml` in XML mode.
An explicit extension is preserved.

```powershell
docxers .\report.txt
docxers .\report.txt .\build\report.docx
docxers .\report.txt .\build\report.xml -xml
```

## Source language

### Complete example

```text
filename quarterly_report

header start
Quarterly report
header end

footer start
Confidential
page number
footer end

pack title start
paragraph align center
font bold
color 000000
pack end

text start
unpack title
heading 1
Sales summary

list bullet start
item North region: 120
item South region: 95
list end

table start
row Region | Sales
row North | 120
row South | 95
table end

page break
link https://example.com/report | View the online report
image "assets/chart.png" 120 70
text end
```

This creates `quarterly_report.docx` beside the source file. Each ordinary
source line becomes a paragraph. Blank lines create empty paragraphs.

### Filename

```text
filename report
```

Use the name without an extension. A command-line output path takes precedence
over this value.

### Formatting

Formatted text belongs inside `text start` / `text end`. `text begin` is an
alias for `text start`.

```text
paragraph align left
paragraph align center
paragraph align right
paragraph align justify

heading 1
heading 2
```

Heading levels range from 1 to 6 and use built-in Word heading styles.

```text
font family Arial
font family "Times New Roman"
font size 12
font bold
font italic
font underline
font normal

color ff0000
color 000000
color efefef
```

Font sizes are specified in points (1–1638). Colors are six-digit hexadecimal
RGB values. `font normal` turns off bold, italic, underline, subscript, and
superscript.

Font family and other text formatting apply to subsequent text within the
current text block. Use `persist` to carry a property into later text blocks.

Subscript and superscript are inline properties. Wrap only the affected text
in angle delimiters:

```text
The formula is H font subscript >2<O and x font superscript >2<.
```

The resulting paragraph contains multiple inline runs: ordinary text, a
subscript run, more ordinary text, and a superscript run. The properties apply
only to the text between `>` and `<`.

The document model follows this hierarchy:

```text
Document
└── block-level elements (paragraphs, lists, tables, page breaks, images, font)
    └── inline elements (text runs and hyperlinks)
        └── properties (font family, font size, subscript, alignment, ...)
            └── values (strings, integers, booleans, ...)
```

This keeps content and formatting separate: for example, `font family "Times
New Roman"` sets a string-valued run property, while `font subscript >2<`
applies a boolean-style vertical-position property only to one inline run.

### Formatting packs and persistence

Define packs outside text blocks. Pack definitions add no document content:

```text
pack emphasis start
font bold
color ff0000
pack end
```

Apply a pack in a text block with `unpack emphasis`. Packs can be composed in
sequence; later pack values override properties they define. Pack and other
local formatting resets at `text end`.

Prefix a formatting command with `persist` to carry its property into later
text blocks:

```text
persist font bold
```

The two-line form is also accepted:

```text
persist
font bold
```

Persistent properties are inherited by each text block. A local command or
pack can override one for that block; the persistent value returns at `text
end`. Ordinary text outside text blocks remains plain.

Leading and trailing whitespace around a source text line is ignored. Spaces
between words are preserved. This avoids editor indentation unexpectedly
adding whitespace to every generated paragraph.

### Lists

Lists must be inside a text block. Each item starts with `item`:

```text
list bullet start
item First point
item Second point
list end

list numbered start
item First step
item Second step
list end
```

All items in a list use the same numbering level. Nested lists are not
currently supported.

### Tables

Tables must be inside a text block. Use one pipe-separated `row` command per
row. Rows must have the same number of non-empty cells:

```text
table start
row Product | Quantity
row Notebooks | 12
row Pens | 24
table end
```

### Page breaks and hyperlinks

```text
page break
link https://example.com | Example website
```

Links must use HTTP or HTTPS and have a non-empty label.

### Images

```text
image "assets/chart image.png" 120 70
```

Use PNG or JPEG files. The path can be absolute or relative to the source
text file; width and height are required and expressed in millimetres (1–2000).
The original image bytes are embedded in the DOCX.

### Headers, footers, and page numbers

Define at most one default header and one default footer outside text blocks.
Each line becomes a paragraph. Add a dynamic Word page-number field with
`page number`:

```text
header start
Quarterly report
header end

footer start
Confidential
page number
footer end
```

## Rust library API

The crate exposes a public API in addition to the CLI. The main entry points
are [`parse`](src/lib.rs), [`interpret`](src/lib.rs), and
[`write_docx`](src/backend/docx.rs). A basic use from another Rust program:

```rust,no_run
use std::fs::File;

use docxers::{interpret, parse};
use docxers::backend::docx::write_docx;

let source = "text start\nHello from the library\ntext end";
let instructions = parse(source)?;
let document = interpret(&instructions)?;
write_docx(&document, File::create("hello.docx")?)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Use `interpret_with_asset_dir` when image paths should resolve relative to a
specific source directory. The public document model is available under
`docxers::document`; formatting, blocks, paragraphs, runs, tables, lists, and
images can also be constructed programmatically.

API documentation can be generated locally:

```sh
cargo doc --no-deps --open
```
## License

This project is distributed under the MIT license. See [LICENSE](LICENSE).
