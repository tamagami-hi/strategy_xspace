pub const WORD: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    #[error("the payload ends before the value")]
    Short,
    #[error("a string is not UTF-8")]
    NotUtf8,
}

#[derive(Debug, Clone)]
pub struct Wire<'a> {
    bytes: &'a [u8],
    position: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Vector<'a> {
    bytes: &'a [u8],
}

impl<'a> Wire<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.position
    }

    pub fn take(&mut self, len: usize) -> Result<&'a [u8], WireError> {
        let end = self
            .position
            .checked_add(len)
            .filter(|end| *end <= self.bytes.len())
            .ok_or(WireError::Short)?;
        let taken = &self.bytes[self.position..end];
        self.position = end;
        Ok(taken)
    }

    pub fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, WireError> {
        Ok(u16::from_le_bytes(array(self.take(2)?)))
    }

    pub fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(array(self.take(4)?)))
    }

    pub fn u64(&mut self) -> Result<u64, WireError> {
        Ok(u64::from_le_bytes(array(self.take(WORD)?)))
    }

    pub fn i64(&mut self) -> Result<i64, WireError> {
        Ok(i64::from_le_bytes(array(self.take(WORD)?)))
    }

    pub fn f64(&mut self) -> Result<f64, WireError> {
        Ok(f64::from_le_bytes(array(self.take(WORD)?)))
    }

    pub fn string(&mut self) -> Result<&'a str, WireError> {
        let mut ahead = self.clone();
        let len = ahead.count(1)?;
        let text = std::str::from_utf8(ahead.take(len)?).map_err(|_| WireError::NotUtf8)?;
        *self = ahead;
        Ok(text)
    }

    pub fn vector(&mut self) -> Result<Vector<'a>, WireError> {
        let mut ahead = self.clone();
        let count = ahead.count(WORD)?;
        let bytes = ahead.take(count * WORD)?;
        *self = ahead;
        Ok(Vector { bytes })
    }

    pub fn skip_vector(&mut self, element_size: usize) -> Result<usize, WireError> {
        let mut ahead = self.clone();
        let count = ahead.count(element_size)?;
        ahead.take(count * element_size)?;
        *self = ahead;
        Ok(count)
    }

    pub fn u32s(&mut self) -> Result<Vec<u32>, WireError> {
        let mut ahead = self.clone();
        let count = ahead.count(4)?;
        let bytes = ahead.take(count * 4)?;
        *self = ahead;
        let (words, _) = bytes.as_chunks::<4>();
        Ok(words.iter().map(|word| u32::from_le_bytes(*word)).collect())
    }

    fn count(&mut self, element_size: usize) -> Result<usize, WireError> {
        let count = self.u64()?;
        let bytes = count
            .checked_mul(element_size as u64)
            .ok_or(WireError::Short)?;
        if bytes > self.remaining() as u64 {
            return Err(WireError::Short);
        }
        usize::try_from(count).map_err(|_| WireError::Short)
    }
}

impl Vector<'_> {
    pub fn len(&self) -> usize {
        self.bytes.len() / WORD
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn i64(&self, index: usize) -> i64 {
        i64::from_le_bytes(self.word(index))
    }

    pub fn u64(&self, index: usize) -> u64 {
        u64::from_le_bytes(self.word(index))
    }

    fn word(&self, index: usize) -> [u8; WORD] {
        array(&self.bytes[index * WORD..(index + 1) * WORD])
    }
}

pub fn array<const N: usize>(bytes: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(bytes);
    out
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/wire.rs"]
mod tests;
