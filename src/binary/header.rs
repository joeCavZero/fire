pub const FIRE_BINARY_MAGIC: [u8; 4] = *b"fire";
pub const FIRE_BINARY_FORMAT_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireBinaryEndian {
    Little,
    Big,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FireBinaryHeader {
    pub magic: [u8; 4],
    pub format_version: u16,
    pub arch_bits: u8,
    pub endian: FireBinaryEndian,
    pub flags: u32,
}

impl FireBinaryHeader {
    pub fn new() -> Self {
        Self {
            magic: FIRE_BINARY_MAGIC,
            format_version: FIRE_BINARY_FORMAT_VERSION,
            arch_bits: usize::BITS as u8,
            endian: FireBinaryEndian::Little,
            flags: 0,
        }
    }

    pub fn default() -> Self {
        Self::new()
    }
}
