use super::*;
use crate::core::*;

fn binary_invalid_state_error(s: &str) -> FireError {
    FireError::InvalidState(format!("invalid Fireuin binary: {s}"))
}
struct W {
    b: Vec<u8>,
}
impl W {
    fn u8(&mut self, v: u8) {
        self.b.push(v)
    }
    fn u16(&mut self, v: u16) {
        self.b.extend(v.to_le_bytes())
    }
    fn u32(&mut self, v: u32) {
        self.b.extend(v.to_le_bytes())
    }
    fn u64(&mut self, v: u64) {
        self.b.extend(v.to_le_bytes())
    }
    fn text(&mut self, v: &str) {
        self.u64(v.len() as u64);
        self.b.extend(v.as_bytes())
    }
    fn len(&mut self, v: usize) {
        self.u64(v as u64)
    }
}
struct R<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], FireError> {
        if n > self.b.len().saturating_sub(self.p) {
            return Err(binary_invalid_state_error("unexpected end of file"));
        }
        let v = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(v)
    }
    fn u8(&mut self) -> Result<u8, FireError> {
        match self.take(1) {
            Ok(v) => Ok(v[0]),
            Err(e) => Err(e),
        }
    }
    fn u16(&mut self) -> Result<u16, FireError> {
        match self.take(2) {
            Ok(v) => Ok(u16::from_le_bytes([v[0], v[1]])),
            Err(e) => Err(e),
        }
    }
    fn u32(&mut self) -> Result<u32, FireError> {
        match self.take(4) {
            Ok(v) => Ok(u32::from_le_bytes([v[0], v[1], v[2], v[3]])),
            Err(e) => Err(e),
        }
    }
    fn u64(&mut self) -> Result<u64, FireError> {
        match self.take(8) {
            Ok(v) => Ok(u64::from_le_bytes([
                v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7],
            ])),
            Err(e) => Err(e),
        }
    }
    fn len(&mut self) -> Result<usize, FireError> {
        match self.u64() {
            Ok(v) => match usize::try_from(v) {
                Ok(v) => Ok(v),
                Err(_) => Err(binary_invalid_state_error("length exceeds architecture")),
            },
            Err(e) => Err(e),
        }
    }
    fn text(&mut self) -> Result<String, FireError> {
        let n = match self.len() {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        match self.take(n) {
            Ok(v) => match std::str::from_utf8(v) {
                Ok(v) => Ok(v.to_string()),
                Err(_) => Err(binary_invalid_state_error("invalid UTF-8")),
            },
            Err(e) => Err(e),
        }
    }
}

fn wr_ref(w: &mut W, v: &FireBinaryRef) {
    match v {
        FireBinaryRef::Heap(v) => {
            w.u8(0);
            w.u32(v.0)
        }
        FireBinaryRef::External(v) => {
            w.u8(1);
            w.text(v)
        }
    }
}
fn rd_ref(r: &mut R) -> Result<FireBinaryRef, FireError> {
    match r.u8() {
        Ok(0) => match r.u32() {
            Ok(v) => Ok(FireBinaryRef::Heap(FireBinaryHeapId(v))),
            Err(e) => Err(e),
        },
        Ok(1) => match r.text() {
            Ok(v) => Ok(FireBinaryRef::External(v)),
            Err(e) => Err(e),
        },
        Ok(_) => Err(binary_invalid_state_error("invalid reference tag")),
        Err(e) => Err(e),
    }
}
fn wr_cell(w: &mut W, v: &FireBinaryCell) {
    match v {
        FireBinaryCell::Nil => w.u8(0),
        FireBinaryCell::Int(v) => {
            w.u8(1);
            w.u64(*v as u64)
        }
        FireBinaryCell::Uint(v) => {
            w.u8(2);
            w.u64(*v)
        }
        FireBinaryCell::Float32(v) => {
            w.u8(3);
            w.u32(v.to_bits())
        }
        FireBinaryCell::Float64(v) => {
            w.u8(4);
            w.u64(v.to_bits())
        }
        FireBinaryCell::Byte(v) => {
            w.u8(5);
            w.u8(*v)
        }
        FireBinaryCell::Bool(v) => {
            w.u8(6);
            w.u8(*v as u8)
        }
        FireBinaryCell::Reference(v) => {
            w.u8(7);
            wr_ref(w, v)
        }
    }
}
fn rd_cell(r: &mut R) -> Result<FireBinaryCell, FireError> {
    match r.u8() {
        Ok(0) => Ok(FireBinaryCell::Nil),
        Ok(1) => match r.u64() {
            Ok(v) => Ok(FireBinaryCell::Int(v as i64)),
            Err(e) => Err(e),
        },
        Ok(2) => match r.u64() {
            Ok(v) => Ok(FireBinaryCell::Uint(v)),
            Err(e) => Err(e),
        },
        Ok(3) => match r.u32() {
            Ok(v) => Ok(FireBinaryCell::Float32(f32::from_bits(v))),
            Err(e) => Err(e),
        },
        Ok(4) => match r.u64() {
            Ok(v) => Ok(FireBinaryCell::Float64(f64::from_bits(v))),
            Err(e) => Err(e),
        },
        Ok(5) => match r.u8() {
            Ok(v) => Ok(FireBinaryCell::Byte(v)),
            Err(e) => Err(e),
        },
        Ok(6) => match r.u8() {
            Ok(0) => Ok(FireBinaryCell::Bool(false)),
            Ok(1) => Ok(FireBinaryCell::Bool(true)),
            Ok(_) => Err(binary_invalid_state_error("invalid bool")),
            Err(e) => Err(e),
        },
        Ok(7) => match rd_ref(r) {
            Ok(v) => Ok(FireBinaryCell::Reference(v)),
            Err(e) => Err(e),
        },
        Ok(_) => Err(binary_invalid_state_error("invalid cell tag")),
        Err(e) => Err(e),
    }
}
fn wr_bound(w: &mut W, v: &FireBinaryBindedCell) {
    match v {
        FireBinaryBindedCell::Mutable(v) => {
            w.u8(0);
            wr_cell(w, v)
        }
        FireBinaryBindedCell::Immutable(v) => {
            w.u8(1);
            wr_cell(w, v)
        }
    }
}
fn rd_bound(r: &mut R) -> Result<FireBinaryBindedCell, FireError> {
    let t = match r.u8() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let v = match rd_cell(r) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    match t {
        0 => Ok(FireBinaryBindedCell::Mutable(v)),
        1 => Ok(FireBinaryBindedCell::Immutable(v)),
        _ => Err(binary_invalid_state_error("invalid binding tag")),
    }
}
fn wr_fields(w: &mut W, v: &[(String, FireBinaryBindedCell)]) {
    w.len(v.len());
    for (n, x) in v {
        w.text(n);
        wr_bound(w, x)
    }
}
fn rd_fields(r: &mut R) -> Result<Vec<(String, FireBinaryBindedCell)>, FireError> {
    let n = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut o = Vec::with_capacity(n);
    for _ in 0..n {
        let k = match r.text() {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let v = match rd_bound(r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        o.push((k, v))
    }
    Ok(o)
}
fn wr_type(w: &mut W, v: &FireBinaryType) {
    let t = match v {
        FireBinaryType::Nil => 0,
        FireBinaryType::Int => 1,
        FireBinaryType::Uint => 2,
        FireBinaryType::Float32 => 3,
        FireBinaryType::Float64 => 4,
        FireBinaryType::Byte => 5,
        FireBinaryType::Bool => 6,
        FireBinaryType::String => 7,
        FireBinaryType::Object => 8,
        FireBinaryType::Vector(_) => 9,
        FireBinaryType::Type => 10,
        FireBinaryType::Module => 11,
        FireBinaryType::Function => 12,
        FireBinaryType::Operator => 13,
        FireBinaryType::Thread => 14,
        FireBinaryType::Custom(_) => 15,
        FireBinaryType::Any => 16,
    };
    w.u8(t);
    match v {
        FireBinaryType::Vector(x) => wr_type(w, x),
        FireBinaryType::Custom(x) => wr_fields(w, x),
        _ => {}
    }
}
fn rd_type(r: &mut R) -> Result<FireBinaryType, FireError> {
    match r.u8() {
        Ok(0) => Ok(FireBinaryType::Nil),
        Ok(1) => Ok(FireBinaryType::Int),
        Ok(2) => Ok(FireBinaryType::Uint),
        Ok(3) => Ok(FireBinaryType::Float32),
        Ok(4) => Ok(FireBinaryType::Float64),
        Ok(5) => Ok(FireBinaryType::Byte),
        Ok(6) => Ok(FireBinaryType::Bool),
        Ok(7) => Ok(FireBinaryType::String),
        Ok(8) => Ok(FireBinaryType::Object),
        Ok(9) => match rd_type(r) {
            Ok(v) => Ok(FireBinaryType::Vector(Box::new(v))),
            Err(e) => Err(e),
        },
        Ok(10) => Ok(FireBinaryType::Type),
        Ok(11) => Ok(FireBinaryType::Module),
        Ok(12) => Ok(FireBinaryType::Function),
        Ok(13) => Ok(FireBinaryType::Operator),
        Ok(14) => Ok(FireBinaryType::Thread),
        Ok(15) => match rd_fields(r) {
            Ok(v) => Ok(FireBinaryType::Custom(v)),
            Err(e) => Err(e),
        },
        Ok(16) => Ok(FireBinaryType::Any),
        Ok(_) => Err(binary_invalid_state_error("invalid type tag")),
        Err(e) => Err(e),
    }
}

fn wr_instr(w: &mut W, i: &FireBinaryOpcode) {
    use FireBinaryOpcode as O;
    let (t, num, text, rf) = match i {
        O::PushConst(v) => (0, Some(*v), None, None),
        O::MakeImmutable => (1, None, None, None),
        O::PushLocal(v) => (2, Some(*v), None, None),
        O::ReserveLocal(v) => (3, Some(*v), None, None),
        O::StoreLocal(v) => (4, Some(*v), None, None),
        O::PushHeap(v) => (5, None, None, Some(v)),
        O::PushHeapRef(v) => (6, None, None, Some(v)),
        O::StoreHeap => (7, None, None, None),
        O::PushString(v) => (8, None, Some(v), None),
        O::CreateEmptyObject => (9, None, None, None),
        O::CreateEmptyModule => (10, None, None, None),
        O::CreateVector(v) => (11, Some(*v), None, None),
        O::CreateSuperType(v) => (12, Some(*v), None, None),
        O::CreateVectorType => (13, None, None, None),
        O::CreateTypedObject => (14, None, None, None),
        O::Convert => (15, None, None, None),
        O::Duplicate => (16, None, None, None),
        O::Pop => (17, None, None, None),
        O::Swap => (18, None, None, None),
        O::Add => (19, None, None, None),
        O::Subtract => (20, None, None, None),
        O::Multiply => (21, None, None, None),
        O::Divide => (22, None, None, None),
        O::Power => (23, None, None, None),
        O::Remainder => (24, None, None, None),
        O::Negate => (25, None, None, None),
        O::Concat => (26, None, None, None),
        O::And => (27, None, None, None),
        O::Or => (28, None, None, None),
        O::Not => (29, None, None, None),
        O::Equals => (30, None, None, None),
        O::NotEquals => (31, None, None, None),
        O::GreaterThan => (32, None, None, None),
        O::GreaterEqualsThan => (33, None, None, None),
        O::LessThan => (34, None, None, None),
        O::LessEqualsThan => (35, None, None, None),
        O::OperationCall => (36, None, None, None),
        O::TryOperationCall => (37, None, None, None),
        O::FunctionCall(v) => (38, Some(*v), None, None),
        O::FunctionCallSpread(v) => (39, Some(*v), None, None),
        O::TryFunctionCall(v) => (40, Some(*v), None, None),
        O::TryFunctionCallSpread(v) => (41, Some(*v), None, None),
        O::GetIndex => (42, None, None, None),
        O::SetIndex => (43, None, None, None),
        O::GetAttribute(v) => (44, None, Some(v), None),
        O::SetAttribute(v) => (45, None, Some(v), None),
        O::GetMember(v) => (46, None, Some(v), None),
        O::SetMember(v) => (47, None, Some(v), None),
        O::Jump(v) => (48, Some(*v), None, None),
        O::JumpIfTrue(v) => (49, Some(*v), None, None),
        O::JumpIfFalse(v) => (50, Some(*v), None, None),
        O::Return => (51, None, None, None),
    };
    w.u8(t);
    if let Some(v) = num {
        w.u64(v as u64)
    }
    if let Some(v) = text {
        w.text(v)
    }
    if let Some(v) = rf {
        wr_ref(w, v)
    }
}
fn rd_instr(r: &mut R) -> Result<FireBinaryOpcode, FireError> {
    use FireBinaryOpcode as O;
    let t = match r.u8() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    if matches!(
        t,
        0 | 2 | 3 | 4 | 11 | 12 | 38 | 39 | 40 | 41 | 48 | 49 | 50
    ) {
        let v = match r.len() {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        return Ok(match t {
            0 => O::PushConst(v),
            2 => O::PushLocal(v),
            3 => O::ReserveLocal(v),
            4 => O::StoreLocal(v),
            11 => O::CreateVector(v),
            12 => O::CreateSuperType(v),
            38 => O::FunctionCall(v),
            39 => O::FunctionCallSpread(v),
            40 => O::TryFunctionCall(v),
            41 => O::TryFunctionCallSpread(v),
            48 => O::Jump(v),
            49 => O::JumpIfTrue(v),
            _ => O::JumpIfFalse(v),
        });
    }
    if t == 5 || t == 6 {
        let v = match rd_ref(r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        return Ok(if t == 5 {
            O::PushHeap(v)
        } else {
            O::PushHeapRef(v)
        });
    }
    if matches!(t, 8 | 44 | 45 | 46 | 47) {
        let v = match r.text() {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        return Ok(match t {
            8 => O::PushString(v),
            44 => O::GetAttribute(v),
            45 => O::SetAttribute(v),
            46 => O::GetMember(v),
            _ => O::SetMember(v),
        });
    }
    match t {
        1 => Ok(O::MakeImmutable),
        7 => Ok(O::StoreHeap),
        9 => Ok(O::CreateEmptyObject),
        10 => Ok(O::CreateEmptyModule),
        13 => Ok(O::CreateVectorType),
        14 => Ok(O::CreateTypedObject),
        15 => Ok(O::Convert),
        16 => Ok(O::Duplicate),
        17 => Ok(O::Pop),
        18 => Ok(O::Swap),
        19 => Ok(O::Add),
        20 => Ok(O::Subtract),
        21 => Ok(O::Multiply),
        22 => Ok(O::Divide),
        23 => Ok(O::Power),
        24 => Ok(O::Remainder),
        25 => Ok(O::Negate),
        26 => Ok(O::Concat),
        27 => Ok(O::And),
        28 => Ok(O::Or),
        29 => Ok(O::Not),
        30 => Ok(O::Equals),
        31 => Ok(O::NotEquals),
        32 => Ok(O::GreaterThan),
        33 => Ok(O::GreaterEqualsThan),
        34 => Ok(O::LessThan),
        35 => Ok(O::LessEqualsThan),
        36 => Ok(O::OperationCall),
        37 => Ok(O::TryOperationCall),
        42 => Ok(O::GetIndex),
        43 => Ok(O::SetIndex),
        51 => Ok(O::Return),
        _ => Err(binary_invalid_state_error("invalid instruction tag")),
    }
}

fn wr_pos(w: &mut W, v: &FirePosition) {
    w.u64(v.id as u64);
    w.u64(v.line as u64);
    match v.column {
        Some(x) => {
            w.u8(1);
            w.u64(x as u64)
        }
        None => w.u8(0),
    }
}
fn rd_pos(r: &mut R) -> Result<FirePosition, FireError> {
    let id = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let line = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let column = match r.u8() {
        Ok(0) => None,
        Ok(1) => Some(match r.len() {
            Ok(v) => v,
            Err(e) => return Err(e),
        }),
        Ok(_) => return Err(binary_invalid_state_error("invalid option tag")),
        Err(e) => return Err(e),
    };
    Ok(FirePosition::new(id, line, column))
}
fn wr_code(w: &mut W, v: &FireBinaryBytecode) {
    w.len(v.bytecode.len());
    for x in &v.bytecode {
        wr_instr(w, x)
    }
    w.len(v.positions.len());
    for x in &v.positions {
        wr_pos(w, x)
    }
    w.len(v.consts.len());
    for x in &v.consts {
        wr_value(w, x)
    }
    w.len(v.using_values.len());
    for x in &v.using_values {
        wr_ref(w, x)
    }
}
fn rd_code(r: &mut R) -> Result<FireBinaryBytecode, FireError> {
    let n = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut bytecode = Vec::with_capacity(n);
    for _ in 0..n {
        bytecode.push(match rd_instr(r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        })
    }
    let n = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut positions = Vec::with_capacity(n);
    for _ in 0..n {
        positions.push(match rd_pos(r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        })
    }
    let n = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut consts = Vec::with_capacity(n);
    for _ in 0..n {
        consts.push(match rd_value(r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        })
    }
    let n = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut using_values = Vec::with_capacity(n);
    for _ in 0..n {
        using_values.push(match rd_ref(r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        })
    }
    Ok(FireBinaryBytecode {
        bytecode,
        positions,
        consts,
        using_values,
    })
}
fn wr_value(w: &mut W, v: &FireBinaryValue) {
    match v {
        FireBinaryValue::Cell(x) => {
            w.u8(0);
            wr_cell(w, x)
        }
        FireBinaryValue::String(x) => {
            w.u8(1);
            w.text(x)
        }
        FireBinaryValue::Object(x) => {
            w.u8(2);
            wr_fields(w, x)
        }
        FireBinaryValue::Vector(x) => {
            w.u8(3);
            w.len(x.len());
            for v in x {
                wr_bound(w, v)
            }
        }
        FireBinaryValue::Type(x) => {
            w.u8(4);
            wr_type(w, x)
        }
        FireBinaryValue::Module(x) => {
            w.u8(5);
            wr_fields(w, x)
        }
        FireBinaryValue::Function { code, params } => {
            w.u8(6);
            match params {
                FireBytecodeFunctionParams::Fixed(v) => {
                    w.u8(0);
                    w.u64(*v as u64)
                }
                FireBytecodeFunctionParams::Variadic(v) => {
                    w.u8(1);
                    w.u64(*v as u64)
                }
            }
            wr_code(w, code)
        }
        FireBinaryValue::Operation(x) => {
            w.u8(7);
            wr_code(w, x)
        }
    }
}
fn rd_value(r: &mut R) -> Result<FireBinaryValue, FireError> {
    match r.u8() {
        Ok(0) => match rd_cell(r) {
            Ok(v) => Ok(FireBinaryValue::Cell(v)),
            Err(e) => Err(e),
        },
        Ok(1) => match r.text() {
            Ok(v) => Ok(FireBinaryValue::String(v)),
            Err(e) => Err(e),
        },
        Ok(2) => match rd_fields(r) {
            Ok(v) => Ok(FireBinaryValue::Object(v)),
            Err(e) => Err(e),
        },
        Ok(3) => {
            let n = match r.len() {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            let mut o = Vec::with_capacity(n);
            for _ in 0..n {
                o.push(match rd_bound(r) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                })
            }
            Ok(FireBinaryValue::Vector(o))
        }
        Ok(4) => match rd_type(r) {
            Ok(v) => Ok(FireBinaryValue::Type(v)),
            Err(e) => Err(e),
        },
        Ok(5) => match rd_fields(r) {
            Ok(v) => Ok(FireBinaryValue::Module(v)),
            Err(e) => Err(e),
        },
        Ok(6) => {
            let t = match r.u8() {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            let n = match r.len() {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            let params = match t {
                0 => FireBytecodeFunctionParams::Fixed(n),
                1 => FireBytecodeFunctionParams::Variadic(n),
                _ => return Err(binary_invalid_state_error("invalid function params tag")),
            };
            match rd_code(r) {
                Ok(code) => Ok(FireBinaryValue::Function { code, params }),
                Err(e) => Err(e),
            }
        }
        Ok(7) => match rd_code(r) {
            Ok(v) => Ok(FireBinaryValue::Operation(v)),
            Err(e) => Err(e),
        },
        Ok(_) => Err(binary_invalid_state_error("invalid value tag")),
        Err(e) => Err(e),
    }
}

pub fn fire_binary_encode(file: &FireBinaryFile) -> Result<Vec<u8>, FireError> {
    match fire_binary_validate_file(file) {
        Ok(()) => {}
        Err(e) => return Err(e),
    }
    let mut w = W { b: Vec::new() };
    w.b.extend(file.header.magic);
    w.u16(file.header.format_version);
    w.u8(file.header.arch_bits);
    w.u8(match file.header.endian {
        FireBinaryEndian::Little => 0,
        FireBinaryEndian::Big => 1,
    });
    w.u32(file.header.flags);
    w.u8(match file.entry_kind {
        FireBinaryEntryKind::Program => 0,
        FireBinaryEntryKind::Script => 1,
    });
    w.len(file.heap.len());
    for x in &file.heap {
        w.u32(x.id.0);
        wr_value(&mut w, &x.value)
    }
    w.len(file.globals.len());
    for x in &file.globals {
        w.text(&x.name);
        w.u8(x.mutable as u8);
        wr_ref(&mut w, &x.value)
    }
    match &file.init {
        Some(v) => {
            w.u8(1);
            wr_ref(&mut w, v)
        }
        None => w.u8(0),
    }
    Ok(w.b)
}
pub fn fire_binary_decode(bytes: &[u8]) -> Result<FireBinaryFile, FireError> {
    let mut r = R { b: bytes, p: 0 };
    let magic = match r.take(4) {
        Ok(v) => [v[0], v[1], v[2], v[3]],
        Err(e) => return Err(e),
    };
    let format_version = match r.u16() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let arch_bits = match r.u8() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let endian = match r.u8() {
        Ok(0) => FireBinaryEndian::Little,
        Ok(1) => FireBinaryEndian::Big,
        Ok(_) => return Err(binary_invalid_state_error("invalid endian tag")),
        Err(e) => return Err(e),
    };
    let flags = match r.u32() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let entry_kind = match r.u8() {
        Ok(0) => FireBinaryEntryKind::Program,
        Ok(1) => FireBinaryEntryKind::Script,
        Ok(_) => return Err(binary_invalid_state_error("invalid entry kind")),
        Err(e) => return Err(e),
    };
    let n = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut heap = Vec::with_capacity(n);
    for _ in 0..n {
        let id = match r.u32() {
            Ok(v) => FireBinaryHeapId(v),
            Err(e) => return Err(e),
        };
        let value = match rd_value(&mut r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        heap.push(FireBinaryHeapValue { id, value })
    }
    let n = match r.len() {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let mut globals = Vec::with_capacity(n);
    for _ in 0..n {
        let name = match r.text() {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let mutable = match r.u8() {
            Ok(0) => false,
            Ok(1) => true,
            Ok(_) => return Err(binary_invalid_state_error("invalid bool")),
            Err(e) => return Err(e),
        };
        let value = match rd_ref(&mut r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        globals.push(FireBinaryGlobal {
            name,
            mutable,
            value,
        })
    }
    let init = match r.u8() {
        Ok(0) => None,
        Ok(1) => Some(match rd_ref(&mut r) {
            Ok(v) => v,
            Err(e) => return Err(e),
        }),
        Ok(_) => return Err(binary_invalid_state_error("invalid option tag")),
        Err(e) => return Err(e),
    };
    if r.p != bytes.len() {
        return Err(binary_invalid_state_error("trailing bytes"));
    }
    let file = FireBinaryFile {
        header: FireBinaryHeader {
            magic,
            format_version,
            arch_bits,
            endian,
            flags,
        },
        entry_kind,
        heap,
        globals,
        init,
    };
    match fire_binary_validate_file(&file) {
        Ok(()) => Ok(file),
        Err(e) => Err(e),
    }
}
fn valid_ref(v: &FireBinaryRef, n: usize) -> bool {
    match v {
        FireBinaryRef::Heap(v) => (v.0 as usize) < n,
        FireBinaryRef::External(s) => !s.is_empty(),
    }
}
fn validate_code(v: &FireBinaryBytecode, n: usize) -> Result<(), FireError> {
    if !v.positions.is_empty() && v.positions.len() != v.bytecode.len() {
        return Err(binary_invalid_state_error(
            "positions length differs from bytecode length",
        ));
    }
    for i in &v.bytecode {
        match i {
            FireBinaryOpcode::PushConst(x) if *x >= v.consts.len() => {
                return Err(binary_invalid_state_error("constant index out of range"));
            }
            FireBinaryOpcode::Jump(x)
            | FireBinaryOpcode::JumpIfTrue(x)
            | FireBinaryOpcode::JumpIfFalse(x)
                if *x > v.bytecode.len() =>
            {
                return Err(binary_invalid_state_error("jump target out of range"));
            }
            FireBinaryOpcode::PushHeap(x) | FireBinaryOpcode::PushHeapRef(x)
                if !valid_ref(x, n) =>
            {
                return Err(binary_invalid_state_error(
                    "instruction heap id out of range",
                ));
            }
            _ => {}
        }
    }
    for x in &v.using_values {
        if !valid_ref(x, n) {
            return Err(binary_invalid_state_error(
                "using value heap id out of range",
            ));
        }
    }
    Ok(())
}
fn validate_value(v: &FireBinaryValue, n: usize) -> Result<(), FireError> {
    match v {
        FireBinaryValue::Function { code, .. } | FireBinaryValue::Operation(code) => {
            validate_code(code, n)
        }
        _ => Ok(()),
    }
}
pub fn fire_binary_validate_file(file: &FireBinaryFile) -> Result<(), FireError> {
    if file.header.magic != FIRE_BINARY_MAGIC {
        return Err(binary_invalid_state_error("invalid magic"));
    }
    if file.header.format_version != FIRE_BINARY_FORMAT_VERSION {
        return Err(binary_invalid_state_error("unsupported format version"));
    }
    if file.header.endian != FireBinaryEndian::Little {
        return Err(binary_invalid_state_error("unsupported endian"));
    }
    for (index, x) in file.heap.iter().enumerate() {
        if x.id.0 as usize != index {
            return Err(binary_invalid_state_error(
                "heap ids must be contiguous and ordered",
            ));
        }
        match validate_value(&x.value, file.heap.len()) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
    }
    for x in &file.globals {
        if x.name.is_empty() || !valid_ref(&x.value, file.heap.len()) {
            return Err(binary_invalid_state_error("invalid global"));
        }
    }
    if let Some(x) = &file.init {
        if !valid_ref(x, file.heap.len()) {
            return Err(binary_invalid_state_error("invalid init reference"));
        }
    }
    Ok(())
}
