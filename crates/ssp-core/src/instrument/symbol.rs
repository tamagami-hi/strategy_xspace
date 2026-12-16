use crate::instrument::error::KeyError;
use std::fmt;

const WIDTH: usize = 15;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Symbol([u8; WIDTH]);

impl Symbol {
    pub fn new(name: &str) -> Result<Self, KeyError> {
        if name.is_empty() || name.contains([':', '\0']) {
            return Err(KeyError::Malformed { field: "name" });
        }
        if name.len() > WIDTH {
            return Err(KeyError::OutOfRange { field: "name" });
        }
        let mut bytes = [0; WIDTH];
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        Ok(Self(bytes))
    }

    pub fn as_str(&self) -> &str {
        let length = self.0.iter().position(|byte| *byte == 0).unwrap_or(WIDTH);
        std::str::from_utf8(&self.0[..length]).unwrap_or_default()
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl fmt::Debug for Symbol {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/instrument/symbol.rs"]
mod tests;
