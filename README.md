# docxers

`docxers` is a line-oriented text interpreter for creating Microsoft Word
documents. It turns a readable `.txt` source into a `.docx` file, using an
intermediate document model and a WordprocessingML (WML) backend. 
It generates WML with `quick-xml` and packages
the result as a DOCX ZIP archive.

## Features

- Named formatting packs that can be reused in text blocks
- Scoped formatting that resets at the end of each text block
- Persistent style declarations for selected formatting properties
- DOCX output, or the document's WML as standalone XML
- Line-numbered syntax and interpreter errors

## Installation
```bash
git clone https://github.com/Extalogy/docxers
cd docxers
cargo build
```
## Command-line usage

```text
docxers <source.txt> [output-path] [-xml]
```

- `source.txt`: required input file.
- `output-path`: optional destination. If omitted, the `filename` command is
  used, or `output` if the source has no `filename` command.
- `-xml` or `--xml`: write the document's `word/document.xml` WML as a
  standalone XML file instead of creating a DOCX archive.

If the output path has no extension, `.docx` is added, or `.xml` when XML mode
is selected. An explicit extension is preserved.

Examples:

```powershell
docxers .\letter.txt
docxers .\letter.txt .\build\letter.docx
docxers .\letter.txt .\build\letter.xml -xml
```

## Source language

### Example

```text
filename DOCXRS_TEST

pack core start
paragraph align justify
font italic
color efefef
pack end

text start
unpack core
font size 18
hello world from the right side
text end

hello, this line is plain
```

This writes `DOCXRS_TEST.docx` beside the source file. Each ordinary source
line becomes a paragraph. Text outside an explicit text block is plain.

### Document filename

```text
filename report
```

The filename is used when no output path is supplied on the command line.
Provide the name without a `.docx` extension.

### Formatting packs

Define a pack outside text blocks. It stores formatting commands but creates
no document content:

```text
pack heading start
paragraph align center
font bold
color 000000
pack end
```

Apply the pack inside a text block with `unpack heading`. Packs can be composed
in sequence; later packs override properties they define, while other active
properties remain unchanged. A pack's formatting is scoped to the current text
block and resets at `text end`. There is no `repack` command.

### Text blocks and formatting

Every formatted region uses `text start` and `text end`. `text begin` is an
alias for `text start`. Formatting commands and `unpack` apply to following
text in that block. At its end, local formatting resets to defaults, except
for properties declared persistent.

Supported formatting commands:

```text
paragraph align left
paragraph align center
paragraph align right
paragraph align justify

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
RGB values, with or without uppercase letters.

### Persistent styles

Prefix a formatting command with `persist` to carry its property into later
text blocks:

```text
persist font bold
```

The equivalent two-line form is also accepted:

```text
persist
font bold
```

Persistent properties are inherited by each text block. A local command or
pack can override one for that block; the persistent value is restored after
`text end`. Ordinary text outside text blocks remains plain.

## Development

Run the test suite and linter from the repository root:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

Check what will be included in a package before publishing:

```sh
cargo package --list
cargo publish --dry-run --locked
```

For publishing, log in to crates.io with `cargo login`, then run
`cargo publish --locked`. Never commit an API token. Published crate versions
are immutable; increment `version` in `Cargo.toml` for each release.

## License

Licensed under either of the following, at your option:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))
