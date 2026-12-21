use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Rem, RemAssign, Sub, SubAssign};

use crate::core::FireBinded;

pub type FireBindedHeapPtr = FireBinded<FireHeapPtr>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FireHeapPtr(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FireNamePoolPtr(pub usize);

impl From<usize> for FireHeapPtr {
    fn from(value: usize) -> Self {
        Self(value)
    }
}

impl From<FireHeapPtr> for usize {
    fn from(value: FireHeapPtr) -> Self {
        value.0
    }
}

impl Add<usize> for FireHeapPtr {
    type Output = Self;

    fn add(self, rhs: usize) -> Self {
        Self(self.0 + rhs)
    }
}

impl AddAssign<usize> for FireHeapPtr {
    fn add_assign(&mut self, rhs: usize) {
        self.0 += rhs;
    }
}

impl Sub<usize> for FireHeapPtr {
    type Output = Self;

    fn sub(self, rhs: usize) -> Self {
        Self(self.0 - rhs)
    }
}

impl SubAssign<usize> for FireHeapPtr {
    fn sub_assign(&mut self, rhs: usize) {
        self.0 -= rhs;
    }
}

impl Mul<usize> for FireHeapPtr {
    type Output = Self;

    fn mul(self, rhs: usize) -> Self {
        Self(self.0 * rhs)
    }
}

impl MulAssign<usize> for FireHeapPtr {
    fn mul_assign(&mut self, rhs: usize) {
        self.0 *= rhs;
    }
}

impl Div<usize> for FireHeapPtr {
    type Output = Self;

    fn div(self, rhs: usize) -> Self {
        Self(self.0 / rhs)
    }
}

impl DivAssign<usize> for FireHeapPtr {
    fn div_assign(&mut self, rhs: usize) {
        self.0 /= rhs;
    }
}

impl Rem<usize> for FireHeapPtr {
    type Output = Self;

    fn rem(self, rhs: usize) -> Self {
        Self(self.0 % rhs)
    }
}

impl RemAssign<usize> for FireHeapPtr {
    fn rem_assign(&mut self, rhs: usize) {
        self.0 %= rhs;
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
