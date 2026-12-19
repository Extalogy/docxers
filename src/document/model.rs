use super::formatting::Formatting;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub filename: String,
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paragraph {
    pub runs: Vec<Run>,
    pub formatting: Formatting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub formatting: Formatting,
}

impl Document {
    pub fn new(filename: impl Into<String>) -> Self {
        Self {
            filename: filename.into(),
            paragraphs: Vec::new(),
        }
    }

    pub fn push_text(&mut self, text: String, formatting: Formatting) {
        self.paragraphs.push(Paragraph {
            runs: vec![Run {
                text,
                formatting: formatting.clone(),
            }],
            formatting,
        });
    }
}
