use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Rem, RemAssign, Sub, SubAssign};

use crate::core::FireBinded;

pub type FireBindedHeapPtr = FireBinded<FireHeapPtr>;

/// Where a value is in the `FireHeap`: its position in the low 32 bits and the
/// generation of that position in the high ones. It is a `u64` because `usize`
/// has only 32 bits in some targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FireHeapPtr(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FireNamePoolPtr(pub usize);

impl FireHeapPtr {
    pub(crate) fn new(position: u32, generation: u32) -> Self {
        Self(u64::from(generation) << 32 | u64::from(position))
    }

    pub(crate) fn position(self) -> u32 {
        self.0 as u32
    }

    pub(crate) fn generation(self) -> u32 {
        (self.0 >> 32) as u32
    }
}

impl From<usize> for FireNamePoolPtr {
    fn from(value: usize) -> Self {
        Self(value)
    }
}

impl From<FireNamePoolPtr> for usize {
    fn from(value: FireNamePoolPtr) -> Self {
        value.0
    }
}

impl Add<usize> for FireNamePoolPtr {
    type Output = Self;

    fn add(self, rhs: usize) -> Self {
        Self(self.0 + rhs)
    }
}

impl AddAssign<usize> for FireNamePoolPtr {
    fn add_assign(&mut self, rhs: usize) {
        self.0 += rhs;
    }
}

impl Sub<usize> for FireNamePoolPtr {
    type Output = Self;

    fn sub(self, rhs: usize) -> Self {
        Self(self.0 - rhs)
    }
}

impl SubAssign<usize> for FireNamePoolPtr {
    fn sub_assign(&mut self, rhs: usize) {
        self.0 -= rhs;
    }
}

impl Mul<usize> for FireNamePoolPtr {
    type Output = Self;

    fn mul(self, rhs: usize) -> Self {
        Self(self.0 * rhs)
    }
}

impl MulAssign<usize> for FireNamePoolPtr {
    fn mul_assign(&mut self, rhs: usize) {
        self.0 *= rhs;
    }
}

impl Div<usize> for FireNamePoolPtr {
    type Output = Self;

    fn div(self, rhs: usize) -> Self {
        Self(self.0 / rhs)
    }
}

impl DivAssign<usize> for FireNamePoolPtr {
    fn div_assign(&mut self, rhs: usize) {
        self.0 /= rhs;
    }
}

impl Rem<usize> for FireNamePoolPtr {
    type Output = Self;

    fn rem(self, rhs: usize) -> Self {
        Self(self.0 % rhs)
    }
}

impl RemAssign<usize> for FireNamePoolPtr {
    fn rem_assign(&mut self, rhs: usize) {
        self.0 %= rhs;
    }
}
