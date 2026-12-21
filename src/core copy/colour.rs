#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FireColour {
    Red,   // not passed
    Black, // passed
}

#[derive(Debug, Clone)]
pub struct FireColoured<T> {
    pub colour: FireColour,
    pub value: T,
}

impl<T> FireColoured<T> {
    pub fn new(value: T) -> Self {
        Self {
            colour: FireColour::Black,
            value: value,
        }
    }

    pub fn paint(&mut self, colour: FireColour) {
        self.colour = colour
    }
}
