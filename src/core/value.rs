use crate::core::*;

pub type FireColouredValue = FireColoured<FireValue>;

#[derive(Debug, Clone)]
pub enum FireValue {
    Cell(FireCell),
    Box(FireBox),
}

impl FireValue {
    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Cell(left), Self::Cell(right)) => left.equals(right),
            (Self::Box(left), Self::Box(right)) => left.equals(right),
            _ => false,
        }
    }

    pub fn greater_than(&self, rhs: &Self) -> Result<bool, FireError> {
        match (self, rhs) {
            (Self::Cell(left), Self::Cell(right)) => left.greater_than(right),

            (Self::Box(FireBox::String(left)), Self::Box(FireBox::String(right))) => {
                Ok(left > right)
            }

            _ => Err(FireError::InvalidBinaryOperationValue {
                operator: ">".to_string(),
                left: self.clone(),
                right: rhs.clone(),
            }),
        }
    }

    pub fn greater_equals_than(&self, rhs: &Self) -> Result<bool, FireError> {
        match (self, rhs) {
            (Self::Cell(left), Self::Cell(right)) => left.greater_equals_than(right),

            (Self::Box(FireBox::String(left)), Self::Box(FireBox::String(right))) => {
                Ok(left >= right)
            }

            _ => Err(FireError::InvalidBinaryOperationValue {
                operator: ">=".to_string(),
                left: self.clone(),
                right: rhs.clone(),
            }),
        }
    }

    pub fn less_than(&self, rhs: &Self) -> Result<bool, FireError> {
        match (self, rhs) {
            (Self::Cell(left), Self::Cell(right)) => left.less_than(right),

            (Self::Box(FireBox::String(left)), Self::Box(FireBox::String(right))) => {
                Ok(left < right)
            }

            _ => Err(FireError::InvalidBinaryOperationValue {
                operator: "<".to_string(),
                left: self.clone(),
                right: rhs.clone(),
            }),
        }
    }

    pub fn less_equals_than(&self, rhs: &Self) -> Result<bool, FireError> {
        match (self, rhs) {
            (Self::Cell(left), Self::Cell(right)) => left.less_equals_than(right),

            (Self::Box(FireBox::String(left)), Self::Box(FireBox::String(right))) => {
                Ok(left <= right)
            }

            _ => Err(FireError::InvalidBinaryOperationValue {
                operator: "<=".to_string(),
                left: self.clone(),
                right: rhs.clone(),
            }),
        }
    }

    pub fn convert(self, target_type: FireType) -> Result<FireValue, FireError> {
        let from = self.clone();
        let to = target_type.clone();

        fn cell_to_value(cell: &FireCell) -> FireValue {
            FireValue::Cell(cell.clone())
        }

        fn value_impl_custom_type(value: &FireValue, custom_type: &FireCustomType) -> bool {
            match value {
                FireValue::Box(FireBox::Object(obj)) => custom_type
                    .fields
                    .keys()
                    .all(|name| obj.fields.contains_key(name)),

                _ => false,
            }
        }

        match (self, target_type) {
            // Any
            (value, FireType::Any) => Ok(value),

            // Same primitive
            (FireValue::Cell(FireCell::Nil), FireType::Nil) => Ok(FireValue::Cell(FireCell::Nil)),
            (FireValue::Cell(FireCell::Int(value)), FireType::Int) => {
                Ok(FireValue::Cell(FireCell::Int(value)))
            }
            (FireValue::Cell(FireCell::Uint(value)), FireType::Uint) => {
                Ok(FireValue::Cell(FireCell::Uint(value)))
            }
            (FireValue::Cell(FireCell::Byte(value)), FireType::Byte) => {
                Ok(FireValue::Cell(FireCell::Byte(value)))
            }
            (FireValue::Cell(FireCell::Float32(value)), FireType::Float32) => {
                Ok(FireValue::Cell(FireCell::Float32(value)))
            }
            (FireValue::Cell(FireCell::Float64(value)), FireType::Float64) => {
                Ok(FireValue::Cell(FireCell::Float64(value)))
            }
            (FireValue::Cell(FireCell::Bool(value)), FireType::Bool) => {
                Ok(FireValue::Cell(FireCell::Bool(value)))
            }

            // Int
            (FireValue::Cell(FireCell::Int(value)), FireType::Uint) => usize::try_from(value)
                .map(|value| FireValue::Cell(FireCell::Uint(value)))
                .map_err(|_| FireError::InvalidConversion { from, to }),
            (FireValue::Cell(FireCell::Int(value)), FireType::Byte) => u8::try_from(value)
                .map(|value| FireValue::Cell(FireCell::Byte(value)))
                .map_err(|_| FireError::InvalidConversion { from, to }),
            (FireValue::Cell(FireCell::Int(value)), FireType::Float32) => {
                Ok(FireValue::Cell(FireCell::Float32(value as f32)))
            }
            (FireValue::Cell(FireCell::Int(value)), FireType::Float64) => {
                Ok(FireValue::Cell(FireCell::Float64(value as f64)))
            }

            // Uint
            (FireValue::Cell(FireCell::Uint(value)), FireType::Int) => isize::try_from(value)
                .map(|value| FireValue::Cell(FireCell::Int(value)))
                .map_err(|_| FireError::InvalidConversion { from, to }),
            (FireValue::Cell(FireCell::Uint(value)), FireType::Byte) => u8::try_from(value)
                .map(|value| FireValue::Cell(FireCell::Byte(value)))
                .map_err(|_| FireError::InvalidConversion { from, to }),
            (FireValue::Cell(FireCell::Uint(value)), FireType::Float32) => {
                Ok(FireValue::Cell(FireCell::Float32(value as f32)))
            }
            (FireValue::Cell(FireCell::Uint(value)), FireType::Float64) => {
                Ok(FireValue::Cell(FireCell::Float64(value as f64)))
            }

            // Byte
            (FireValue::Cell(FireCell::Byte(value)), FireType::Int) => {
                Ok(FireValue::Cell(FireCell::Int(value as isize)))
            }
            (FireValue::Cell(FireCell::Byte(value)), FireType::Uint) => {
                Ok(FireValue::Cell(FireCell::Uint(value as usize)))
            }
            (FireValue::Cell(FireCell::Byte(value)), FireType::Float32) => {
                Ok(FireValue::Cell(FireCell::Float32(value as f32)))
            }
            (FireValue::Cell(FireCell::Byte(value)), FireType::Float64) => {
                Ok(FireValue::Cell(FireCell::Float64(value as f64)))
            }

            // Float32
            (FireValue::Cell(FireCell::Float32(value)), FireType::Float64) => {
                Ok(FireValue::Cell(FireCell::Float64(value as f64)))
            }
            (FireValue::Cell(FireCell::Float32(value)), FireType::Int) => {
                if value.is_finite() && value >= isize::MIN as f32 && value <= isize::MAX as f32 {
                    Ok(FireValue::Cell(FireCell::Int(value as isize)))
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }
            (FireValue::Cell(FireCell::Float32(value)), FireType::Uint) => {
                if value.is_finite() && value >= 0.0 && value <= usize::MAX as f32 {
                    Ok(FireValue::Cell(FireCell::Uint(value as usize)))
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }
            (FireValue::Cell(FireCell::Float32(value)), FireType::Byte) => {
                if value.is_finite() && value >= u8::MIN as f32 && value <= u8::MAX as f32 {
                    Ok(FireValue::Cell(FireCell::Byte(value as u8)))
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }

            // Float64
            (FireValue::Cell(FireCell::Float64(value)), FireType::Float32) => {
                if value.is_finite() && value >= f32::MIN as f64 && value <= f32::MAX as f64 {
                    Ok(FireValue::Cell(FireCell::Float32(value as f32)))
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }
            (FireValue::Cell(FireCell::Float64(value)), FireType::Int) => {
                if value.is_finite() && value >= isize::MIN as f64 && value <= isize::MAX as f64 {
                    Ok(FireValue::Cell(FireCell::Int(value as isize)))
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }
            (FireValue::Cell(FireCell::Float64(value)), FireType::Uint) => {
                if value.is_finite() && value >= 0.0 && value <= usize::MAX as f64 {
                    Ok(FireValue::Cell(FireCell::Uint(value as usize)))
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }
            (FireValue::Cell(FireCell::Float64(value)), FireType::Byte) => {
                if value.is_finite() && value >= u8::MIN as f64 && value <= u8::MAX as f64 {
                    Ok(FireValue::Cell(FireCell::Byte(value as u8)))
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }

            // Same heap type
            (FireValue::Box(FireBox::String(value)), FireType::String) => {
                Ok(FireValue::Box(FireBox::String(value)))
            }
            (FireValue::Box(FireBox::Object(value)), FireType::Object) => {
                Ok(FireValue::Box(FireBox::Object(value)))
            }
            (FireValue::Box(FireBox::Type(value)), FireType::Type) => {
                Ok(FireValue::Box(FireBox::Type(value)))
            }
            (FireValue::Box(FireBox::Module(value)), FireType::Module) => {
                Ok(FireValue::Box(FireBox::Module(value)))
            }
            (FireValue::Box(FireBox::Function(value)), FireType::Function) => {
                Ok(FireValue::Box(FireBox::Function(value)))
            }
            (FireValue::Box(FireBox::Operation(value)), FireType::Operator) => {
                Ok(FireValue::Box(FireBox::Operation(value)))
            }
            (FireValue::Box(FireBox::Thread(value)), FireType::Thread) => {
                Ok(FireValue::Box(FireBox::Thread(value)))
            }

            // Vector with inner type check
            (FireValue::Box(FireBox::Vector(vector)), FireType::Vector(inner_type)) => {
                if inner_type.equals(&FireType::Any) {
                    return Ok(FireValue::Box(FireBox::Vector(vector)));
                }

                for item in &vector.values {
                    let item_value = cell_to_value(item.value());

                    if item_value.convert((*inner_type).clone()).is_err() {
                        return Err(FireError::InvalidConversion { from, to });
                    }
                }

                Ok(FireValue::Box(FireBox::Vector(vector)))
            }

            // Map with key and value type checks
            (FireValue::Box(FireBox::Map(map)), FireType::Map(key_type, value_type)) => {
                for (key, value) in map.entries() {
                    if !key_type.equals(&FireType::Any) && !key.has_type(&key_type) {
                        return Err(FireError::InvalidConversion { from, to });
                    }

                    if !value_type.equals(&FireType::Any)
                        && cell_to_value(value.value())
                            .convert((*value_type).clone())
                            .is_err()
                    {
                        return Err(FireError::InvalidConversion { from, to });
                    }
                }

                Ok(FireValue::Box(FireBox::Map(map)))
            }

            // Custom structural cast
            (value, FireType::Custom(custom_type)) => {
                if value_impl_custom_type(&value, &custom_type) {
                    Ok(value)
                } else {
                    Err(FireError::InvalidConversion { from, to })
                }
            }

            // Any type -> String, except references/complex boxes
            (value, FireType::String) => {
                let converted = match value {
                    FireValue::Cell(FireCell::Nil) => "nil".to_string(),
                    FireValue::Cell(FireCell::Int(value)) => value.to_string(),
                    FireValue::Cell(FireCell::Uint(value)) => value.to_string(),
                    FireValue::Cell(FireCell::Byte(value)) => value.to_string(),
                    FireValue::Cell(FireCell::Float32(value)) => value.to_string(),
                    FireValue::Cell(FireCell::Float64(value)) => value.to_string(),
                    FireValue::Cell(FireCell::Bool(value)) => value.to_string(),

                    FireValue::Cell(FireCell::Reference(_)) => {
                        return Err(FireError::InvalidConversion { from, to });
                    }

                    FireValue::Box(FireBox::String(value)) => value,

                    FireValue::Box(
                        FireBox::Object(_)
                        | FireBox::Vector(_)
                        | FireBox::Map(_)
                        | FireBox::Type(_)
                        | FireBox::Module(_)
                        | FireBox::Thread(_)
                        | FireBox::Function(_)
                        | FireBox::Operation(_),
                    ) => {
                        return Err(FireError::InvalidConversion { from, to });
                    }
                };

                Ok(FireValue::Box(FireBox::String(converted)))
            }

            _ => Err(FireError::InvalidConversion { from, to }),
        }
    }
}
