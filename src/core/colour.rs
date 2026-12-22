use crate::core::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FireColour {
    Red,   // not passed
    Black, // passed
}

#[derive(Debug, Clone)]
pub struct FireColoured<T> {
    pub colour: FireColour,
    pub value: T,
    /// Set by `FireEnv::freeze`. There is no way back.
    frozen: bool,
}

impl<T> FireColoured<T> {
    pub fn new(value: T) -> Self {
        Self {
            colour: FireColour::Black,
            value: value,
            frozen: false,
        }
    }

    /// Marks only this value: `FireEnv::freeze` is the one that goes deep.
    pub(crate) fn freeze(&mut self) {
        self.frozen = true;
    }

    pub fn paint(&mut self, colour: FireColour) {
        self.colour = colour
    }
}

impl FireColoured<FireValue> {
    /// The value can no longer change: it was frozen, or it is a string.
    pub fn is_frozen(&self) -> bool {
        self.frozen || matches!(self.value, FireValue::Box(FireBox::String(_)))
    }
}
