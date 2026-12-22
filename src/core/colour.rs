#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FireColour {
    Red,   // not passed
    Black, // passed
}

#[derive(Debug, Clone)]
pub struct FireColoured<T> {
    pub colour: FireColour,
    pub value: T,
    /// The value can no longer change. There is no way back.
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

    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    /// Marks only this value: `FireEnv::freeze` is the one that goes deep.
    pub(crate) fn freeze(&mut self) {
        self.frozen = true;
    }

    pub fn paint(&mut self, colour: FireColour) {
        self.colour = colour
    }
}
