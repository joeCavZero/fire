use std::collections::HashMap;

use crate::core::*;

#[derive(Debug, Clone)]
pub enum FireType {
    Nil,

    Int,
    Uint,
    Float32,
    Float64,
    Byte,
    Bool,
    String,

    Object,
    /// `vec`: any vector. Item types are not part of the runtime type.
    Vector,
    /// `map`: any map. Key and value types are not part of the runtime type.
    Map,

    Type,
    Module,

    Function,
    Operator,
    Thread,

    Custom(FireCustomType),

    Any,
}

#[derive(Debug, Clone)]
pub struct FireCustomType {
    pub fields: HashMap<FireNamePoolPtr, FireBindedCell>,
}

impl FireType {
    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Custom(left), Self::Custom(right)) => left.equals(right),
            (Self::Nil, Self::Nil)
            | (Self::Int, Self::Int)
            | (Self::Uint, Self::Uint)
            | (Self::Float32, Self::Float32)
            | (Self::Float64, Self::Float64)
            | (Self::Byte, Self::Byte)
            | (Self::Bool, Self::Bool)
            | (Self::String, Self::String)
            | (Self::Object, Self::Object)
            | (Self::Vector, Self::Vector)
            | (Self::Map, Self::Map)
            | (Self::Type, Self::Type)
            | (Self::Module, Self::Module)
            | (Self::Function, Self::Function)
            | (Self::Operator, Self::Operator)
            | (Self::Thread, Self::Thread)
            | (Self::Any, Self::Any) => true,
            _ => false,
        }
    }
}

impl FireCustomType {
    pub fn new_super_type(custom_types: Vec<FireCustomType>) -> FireCustomType {
        let mut fields = HashMap::new();

        for custom_type in custom_types {
            for (name, value) in custom_type.fields {
                fields.insert(name, value);
            }
        }

        FireCustomType { fields }
    }

    pub fn equals(&self, rhs: &Self) -> bool {
        self.fields.len() == rhs.fields.len()
            && self
                .fields
                .iter()
                .all(|(name, value)| match rhs.fields.get(name) {
                    Some(rhs_value) => value.equals(rhs_value),
                    None => false,
                })
    }
}
