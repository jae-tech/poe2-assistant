//! Other systems have no such ramp. This only lets the app build there.

use crate::Ramp;

pub fn brightness(_window: isize) -> Option<f64> {
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor(String);

impl Monitor {
    pub fn of(_window: isize) -> Option<Self> {
        None
    }

    pub fn named(name: String) -> Self {
        Self(name)
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    pub fn ramp(&self) -> Option<Ramp> {
        None
    }

    pub fn set_ramp(&self, _ramp: &Ramp) -> bool {
        false
    }

    pub fn is_hdr(&self) -> bool {
        false
    }
}
