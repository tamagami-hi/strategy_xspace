use super::Error;

pub const VERSION_FOLDER: &str = "v2";

pub const SYSTEM_JOB_BYTES: usize = 96 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    SecurityMajor,
    SecondMajor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    capacity: u32,
    seconds: u32,
    securities: u32,
    orientation: Orientation,
}

impl Layout {
    pub fn new(
        capacity: u32,
        seconds: u32,
        securities: u32,
        orientation: Orientation,
        limit: usize,
    ) -> Result<Self, Error> {
        if !matches!(capacity, 1024 | 3600) || seconds == 0 || seconds > capacity || securities == 0
        {
            return Err(Error::Dimensions);
        }
        let cells = (seconds as usize)
            .checked_mul(securities as usize)
            .ok_or(Error::Length)?;
        let raw = cells
            .checked_mul(8)
            .and_then(|words| words.checked_add(cells.div_ceil(8)))
            .ok_or(Error::Length)?;
        check_buffers(raw, limit)?;
        Ok(Self {
            capacity,
            seconds,
            securities,
            orientation,
        })
    }

    pub fn capacity(self) -> u32 {
        self.capacity
    }
    pub fn seconds(self) -> u32 {
        self.seconds
    }
    pub fn securities(self) -> u32 {
        self.securities
    }
    pub fn orientation(self) -> Orientation {
        self.orientation
    }
    pub fn raw_len(self) -> usize {
        self.mask_len() + self.cells() * 8
    }
    pub fn mask_len(self) -> usize {
        self.cells().div_ceil(8)
    }

    pub fn value_offset(self, security: u32, second: u32) -> Result<usize, Error> {
        if second >= self.seconds {
            return Err(Error::Index);
        }
        let (first, stride) = self.strip(security)?;
        Ok(self.mask_len() + (first + second as usize * stride) * 8)
    }

    pub(super) fn strip(self, security: u32) -> Result<(usize, usize), Error> {
        if security >= self.securities {
            return Err(Error::Index);
        }
        Ok(match self.orientation {
            Orientation::SecurityMajor => (security as usize * self.seconds as usize, 1),
            Orientation::SecondMajor => (security as usize, self.securities as usize),
        })
    }

    pub(super) fn cells(self) -> usize {
        self.seconds as usize * self.securities as usize
    }
}

impl Orientation {
    pub(super) fn code(self) -> u8 {
        match self {
            Self::SecurityMajor => 1,
            Self::SecondMajor => 2,
        }
    }

    pub(super) fn parse(code: u8) -> Result<Self, Error> {
        match code {
            1 => Ok(Self::SecurityMajor),
            2 => Ok(Self::SecondMajor),
            _ => Err(Error::Header),
        }
    }
}

pub(super) fn check_buffers(required: usize, limit: usize) -> Result<(), Error> {
    if limit > SYSTEM_JOB_BYTES || required > limit {
        return Err(Error::BufferLimit { required, limit });
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/layout.rs"]
mod tests;
