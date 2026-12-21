use std::collections::HashMap;

use crate::core::boxed::*;
use crate::core::cell::*;
use crate::core::error::*;
use crate::core::typing::*;
use crate::core::value::*;

/// A map key. Only `int`, `uint`, `byte`, `bool` and `string` values can be
/// keys. There is no implicit conversion between them: `1` (int) and `1u`
/// (uint) are different keys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FireMapKey {
    Int(isize),
    Uint(usize),
    Byte(u8),
    Bool(bool),
    String(String),
}

impl FireMapKey {
    /// The key for a resolved value (references already followed), or an
    /// error naming why the value cannot be a key.
    pub fn from_value(value: &FireValue) -> Result<Self, FireError> {
        match value {
            FireValue::Cell(FireCell::Int(value)) => Ok(Self::Int(*value)),
            FireValue::Cell(FireCell::Uint(value)) => Ok(Self::Uint(*value)),
            FireValue::Cell(FireCell::Byte(value)) => Ok(Self::Byte(*value)),
            FireValue::Cell(FireCell::Bool(value)) => Ok(Self::Bool(*value)),
            FireValue::Box(FireBox::String(value)) => Ok(Self::String(value.clone())),

            other => Err(FireError::InvalidMapKey(format!(
                "map keys must be int, uint, byte, bool or string, not {}",
                map_key_kind_name(other)
            ))),
        }
    }

    pub fn to_value(&self) -> FireValue {
        match self {
            Self::Int(value) => FireValue::Cell(FireCell::Int(*value)),
            Self::Uint(value) => FireValue::Cell(FireCell::Uint(*value)),
            Self::Byte(value) => FireValue::Cell(FireCell::Byte(*value)),
            Self::Bool(value) => FireValue::Cell(FireCell::Bool(*value)),
            Self::String(value) => FireValue::Box(FireBox::String(value.clone())),
        }
    }

    /// Whether the key is exactly of type `key_type` (no conversion).
    pub fn has_type(&self, key_type: &FireType) -> bool {
        matches!(
            (self, key_type),
            (Self::Int(_), FireType::Int)
                | (Self::Uint(_), FireType::Uint)
                | (Self::Byte(_), FireType::Byte)
                | (Self::Bool(_), FireType::Bool)
                | (Self::String(_), FireType::String)
        )
    }

    /// The key as Fire source, for error messages (`"a"`, `1`, `1u`).
    pub fn describe(&self) -> String {
        match self {
            Self::Int(value) => value.to_string(),
            Self::Uint(value) => format!("{}u", value),
            Self::Byte(value) => format!("{}b", value),
            Self::Bool(value) => value.to_string(),
            Self::String(value) => format!("{:?}", value),
        }
    }
}

fn map_key_kind_name(value: &FireValue) -> &'static str {
    match value {
        FireValue::Cell(FireCell::Nil) => "nil",
        FireValue::Cell(FireCell::Float32(_)) => "f32",
        FireValue::Cell(FireCell::Float64(_)) => "f64",
        FireValue::Cell(FireCell::Reference(_)) => "reference",
        FireValue::Cell(_) => "value",
        FireValue::Box(FireBox::Object(_)) => "object",
        FireValue::Box(FireBox::Vector(_)) => "vector",
        FireValue::Box(FireBox::Map(_)) => "map",
        FireValue::Box(FireBox::Type(_)) => "type",
        FireValue::Box(FireBox::Module(_)) => "module",
        FireValue::Box(FireBox::Thread(_)) => "thread",
        FireValue::Box(FireBox::Function(_)) => "function",
        FireValue::Box(FireBox::Operation(_)) => "operation",
        FireValue::Box(FireBox::String(_)) => "string",
    }
}

/// A map that keeps insertion order: `keys()` and iteration follow the order
/// in which keys were first inserted. Overwriting a key keeps its position;
/// removing it and inserting it again moves it to the end.
#[derive(Debug, Clone)]
pub struct FireMap {
    entries: Vec<(FireMapKey, FireBindedCell)>,
    positions: HashMap<FireMapKey, usize>,
    /// Changes whenever a key is inserted or removed (not when a value is
    /// overwritten). `for each` uses it to reject such changes mid-iteration.
    version: usize,
}

impl FireMap {
    pub fn new_empty() -> Self {
        Self {
            entries: Vec::new(),
            positions: HashMap::new(),
            version: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn has(&self, key: &FireMapKey) -> bool {
        self.positions.contains_key(key)
    }

    pub fn get(&self, key: &FireMapKey) -> Option<&FireBindedCell> {
        match self.positions.get(key) {
            Some(position) => Some(&self.entries[*position].1),
            None => None,
        }
    }

    pub fn insert(&mut self, key: FireMapKey, value: FireBindedCell) {
        match self.positions.get(&key) {
            Some(position) => self.entries[*position].1 = value,
            None => {
                self.positions.insert(key.clone(), self.entries.len());
                self.entries.push((key, value));
                self.version = self.version.wrapping_add(1);
            }
        }
    }

    pub fn remove(&mut self, key: &FireMapKey) -> Option<FireBindedCell> {
        let position = match self.positions.remove(key) {
            Some(position) => position,
            None => return None,
        };

        let (_, value) = self.entries.remove(position);
        self.version = self.version.wrapping_add(1);

        for (key, _) in self.entries[position..].iter() {
            if let Some(index) = self.positions.get_mut(key) {
                *index -= 1;
            }
        }

        Some(value)
    }

    pub fn version(&self) -> usize {
        self.version
    }

    /// The entry at `index` in insertion order.
    pub fn entry_at(&self, index: usize) -> Option<&(FireMapKey, FireBindedCell)> {
        self.entries.get(index)
    }

    pub fn keys(&self) -> impl Iterator<Item = &FireMapKey> {
        self.entries.iter().map(|(key, _)| key)
    }

    pub fn values(&self) -> impl Iterator<Item = &FireBindedCell> {
        self.entries.iter().map(|(_, value)| value)
    }

    pub fn entries(&self) -> impl Iterator<Item = &(FireMapKey, FireBindedCell)> {
        self.entries.iter()
    }

    /// Same keys bound to equal values; order does not matter.
    pub fn equals(&self, rhs: &Self) -> bool {
        self.len() == rhs.len()
            && self.entries.iter().all(|(key, value)| match rhs.get(key) {
                Some(rhs_value) => value.equals(rhs_value),
                None => false,
            })
    }
}
