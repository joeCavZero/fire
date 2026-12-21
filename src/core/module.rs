use crate::core::cell::*;
use crate::core::utils::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct FireModule {
    pub members: HashMap<FireNamePoolPtr, FireBindedCell>,
}

impl FireModule {
    pub fn new_empty() -> Self {
        Self {
            members: HashMap::new(),
        }
    }
    pub fn equals(&self, rhs: &Self) -> bool {
        self.members.len() == rhs.members.len()
            && self
                .members
                .iter()
                .all(|(name, value)| match rhs.members.get(name) {
                    Some(rhs_value) => value.equals(rhs_value),
                    None => false,
                })
    }
}
