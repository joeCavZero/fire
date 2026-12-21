use crate::core::cell::*;

#[derive(Debug, Clone)]
pub struct FireVector {
    pub values: Vec<FireBindedCell>,
}

impl FireVector {
    pub fn new(values: Vec<FireBindedCell>) -> Self {
        Self { values }
    }
    pub fn new_empty() -> Self {
        Self { values: Vec::new() }
    }

    pub fn push(&mut self, value: FireBindedCell) {
        self.values.push(value);
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&FireBindedCell> {
        self.values.get(index)
    }

    pub fn equals(&self, rhs: &Self) -> bool {
        self.values.len() == rhs.values.len()
            && self
                .values
                .iter()
                .zip(&rhs.values)
                .all(|(left, right)| left.equals(right))
    }
}
