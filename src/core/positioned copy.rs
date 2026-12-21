use crate::core::*;

#[derive(Debug, Clone)]
pub struct FirePositioned<T> {
    pub value: T,
    pub position: FirePosition,
}

impl<T> FirePositioned<T> {
    pub fn new(value: T, position: FirePosition) -> Self {
        Self { value, position }
    }
}
