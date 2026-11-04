use super::Error;
use super::layout::Layout;
use crate::archive::wire::array;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Price,
    Quantity,
}

#[derive(Debug)]
pub struct Block {
    pub(super) layout: Layout,
    pub(super) kind: Kind,
    pub(super) raw: Vec<u8>,
}

impl Block {
    pub fn prices(layout: Layout, values: &[Option<i64>]) -> Result<Self, Error> {
        Self::build(
            layout,
            Kind::Price,
            values.len(),
            values
                .iter()
                .map(|value| value.filter(|price| *price != 0).map(i64::to_le_bytes)),
        )
    }

    pub fn quantities(layout: Layout, values: &[Option<u64>]) -> Result<Self, Error> {
        Self::build(
            layout,
            Kind::Quantity,
            values.len(),
            values.iter().map(|value| value.map(u64::to_le_bytes)),
        )
    }

    pub fn price(&self, security: u32, second: u32) -> Result<Option<i64>, Error> {
        Ok(self
            .word(Kind::Price, security, second)?
            .map(i64::from_le_bytes))
    }
    pub fn quantity(&self, security: u32, second: u32) -> Result<Option<u64>, Error> {
        Ok(self
            .word(Kind::Quantity, security, second)?
            .map(u64::from_le_bytes))
    }
    pub fn raw(&self) -> &[u8] {
        &self.raw
    }
    pub fn layout(&self) -> Layout {
        self.layout
    }
    pub(super) fn kind(&self) -> Kind {
        self.kind
    }

    fn build(
        layout: Layout,
        kind: Kind,
        length: usize,
        values: impl Iterator<Item = Option<[u8; 8]>>,
    ) -> Result<Self, Error> {
        if length != layout.cells() {
            return Err(Error::Length);
        }
        let mut block = Self::blank(layout, kind);
        for (index, value) in values.enumerate() {
            if let Some(word) = value {
                block.set(
                    (index / layout.seconds() as usize) as u32,
                    (index % layout.seconds() as usize) as u32,
                    word,
                )?;
            }
        }
        Ok(block)
    }

    pub(super) fn blank(layout: Layout, kind: Kind) -> Self {
        Self {
            layout,
            kind,
            raw: vec![0; layout.raw_len()],
        }
    }

    pub(super) fn set_price(
        &mut self,
        security: u32,
        second: u32,
        price: Option<i64>,
    ) -> Result<(), Error> {
        match price.filter(|price| *price != 0) {
            Some(price) => self.set(security, second, price.to_le_bytes()),
            None => Ok(()),
        }
    }

    pub(super) fn set_quantity(
        &mut self,
        security: u32,
        second: u32,
        quantity: u64,
    ) -> Result<(), Error> {
        self.set(security, second, quantity.to_le_bytes())
    }

    fn set(&mut self, security: u32, second: u32, word: [u8; 8]) -> Result<(), Error> {
        let offset = self.layout.value_offset(security, second)?;
        let physical = (offset - self.layout.mask_len()) / 8;
        self.raw[physical / 8] |= 1 << (physical % 8);
        self.raw[offset..offset + 8].copy_from_slice(&word);
        Ok(())
    }

    pub(super) fn from_raw(layout: Layout, kind: Kind, raw: Vec<u8>) -> Result<Self, Error> {
        if raw.len() != layout.raw_len() {
            return Err(Error::Length);
        }
        let used = layout.cells() % 8;
        if used != 0 && raw[layout.mask_len() - 1] & !((1u8 << used) - 1) != 0 {
            return Err(Error::NonCanonical);
        }
        for physical in 0..layout.cells() {
            let known = raw[physical / 8] & (1 << (physical % 8)) != 0;
            let offset = layout.mask_len() + physical * 8;
            let zero = raw[offset..offset + 8].iter().all(|byte| *byte == 0);
            if (!known && !zero) || (known && kind == Kind::Price && zero) {
                return Err(Error::NonCanonical);
            }
        }
        Ok(Self { layout, kind, raw })
    }

    fn word(&self, kind: Kind, security: u32, second: u32) -> Result<Option<[u8; 8]>, Error> {
        if self.kind != kind {
            return Err(Error::Kind);
        }
        let offset = self.layout.value_offset(security, second)?;
        let physical = (offset - self.layout.mask_len()) / 8;
        Ok((self.raw[physical / 8] & (1 << (physical % 8)) != 0)
            .then(|| array(&self.raw[offset..offset + 8])))
    }
}

impl Kind {
    pub(super) fn code(self) -> u8 {
        match self {
            Self::Price => 1,
            Self::Quantity => 2,
        }
    }
    pub(super) fn parse(code: u8) -> Result<Self, Error> {
        match code {
            1 => Ok(Self::Price),
            2 => Ok(Self::Quantity),
            _ => Err(Error::Header),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/block.rs"]
mod tests;
