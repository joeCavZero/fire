#[derive(Debug, Clone)]
pub struct FirePosition {
    /// The source id the host passed when loading the source (`position_id`).
    pub id: usize,
    pub line: usize,
    /// Column of the first character, counted from 1. Every character
    /// counts as 1, tabs included. `None` for positions not built from a
    /// token.
    pub column: Option<usize>,
    /// How many characters of the line the token at this position covers,
    /// when the lexer knows it (`None` for tokens spanning several lines and
    /// for positions not built from a token).
    pub length: Option<usize>,
}

impl FirePosition {
    pub fn new(id: usize, line: usize, column: Option<usize>) -> Self {
        Self {
            id,
            line,
            column,
            length: None,
        }
    }

    pub fn with_length(mut self, length: Option<usize>) -> Self {
        self.length = length;
        self
    }

    /// Compares the source id, line and column (not the length).
    pub fn equals(&self, rhs: &Self) -> bool {
        self.id == rhs.id && self.line == rhs.line && self.column == rhs.column
    }
}
