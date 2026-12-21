use crate::core::*;
use crate::lexer::*;

pub type FirePositionedToken = FirePositioned<FireToken>;

impl FirePositioned<FireToken> {
    pub fn from_string(source: String, position: FirePosition) -> Result<Self, FireError> {
        match FireToken::from_string(source) {
            Ok(token) => Ok(Self {
                value: token,
                position,
            }),
            Err(e) => Err(e),
        }
    }

    pub fn new_string(source: String, position: FirePosition) -> Self {
        Self {
            value: FireToken::new_string(source),
            position,
        }
    }

    pub fn token_display(&self) -> String {
        match &self.value {
            FireToken::Identifier(s) => format!("Identifier({})", s),
            FireToken::StringLiteral(s) => format!("String(\"{}\")", s),
            other => format!("{:?}", other),
        }
    }
}
