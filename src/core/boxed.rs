use crate::core::function::*;
use crate::core::map::*;
use crate::core::module::*;
use crate::core::object::*;
use crate::core::operation::*;
use crate::core::thread::*;
use crate::core::typing::*;
use crate::core::vector::*;

#[derive(Debug, Clone)]
pub enum FireBox {
    String(String),
    Object(FireObject),
    Vector(FireVector),
    Map(FireMap),
    Type(FireType),
    Module(FireModule),
    Thread(FireThread),
    Function(FireFunction),
    Operation(FireOperation),
}

impl FireBox {
    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (FireBox::String(a), FireBox::String(b)) => a == b,

            (FireBox::Object(a), FireBox::Object(b)) => a.equals(b),
            (FireBox::Vector(a), FireBox::Vector(b)) => a.equals(b),
            (FireBox::Map(a), FireBox::Map(b)) => a.equals(b),
            (FireBox::Type(a), FireBox::Type(b)) => a.equals(b),
            (FireBox::Module(a), FireBox::Module(b)) => a.equals(b),
            (FireBox::Thread(a), FireBox::Thread(b)) => a.equals(b),
            (FireBox::Function(a), FireBox::Function(b)) => a.equals(b),
            (FireBox::Operation(a), FireBox::Operation(b)) => a.equals(b),

            _ => false,
        }
    }
}
