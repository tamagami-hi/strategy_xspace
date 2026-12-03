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
        let lane = self.lane(Kind::Price, security)?;
        lane.check(second)?;
        Ok(lane.price(second))
    }
    pub fn quantity(&self, security: u32, second: u32) -> Result<Option<u64>, Error> {
        let lane = self.lane(Kind::Quantity, security)?;
        lane.check(second)?;
        Ok(lane.quantity(second))
    }
    pub(super) fn lane(&self, kind: Kind, security: u32) -> Result<Lane<'_>, Error> {
        if self.kind != kind {
            return Err(Error::Kind);
        }
        let (first, stride) = self.layout.strip(security)?;
        Ok(Lane {
            raw: &self.raw,
            kind,
            mask_len: self.layout.mask_len(),
            first,
            stride,
            seconds: self.layout.seconds(),
        })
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
        let (mask, words) = raw.split_at(layout.mask_len());
        let used = layout.cells() % 8;
        if used != 0 && mask[mask.len() - 1] & !((1u8 << used) - 1) != 0 {
            return Err(Error::NonCanonical);
        }
        for (known, group) in mask.iter().zip(words.chunks(64)) {
            let filled = group
                .as_chunks::<8>()
                .0
                .iter()
                .enumerate()
                .fold(0u8, |filled, (at, word)| {
                    filled | (u8::from(u64::from_le_bytes(*word) != 0) << at)
                });
            let known_zero = kind == Kind::Price && known & !filled != 0;
            if filled & !known != 0 || known_zero {
                return Err(Error::NonCanonical);
            }
        }
        Ok(Self { layout, kind, raw })
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Lane<'a> {
    raw: &'a [u8],
    kind: Kind,
    mask_len: usize,
    first: usize,
    stride: usize,
    seconds: u32,
}

impl Lane<'_> {
    pub(super) fn check(&self, second: u32) -> Result<(), Error> {
        if second < self.seconds {
            Ok(())
        } else {
            Err(Error::Index)
        }
    }

    pub(super) fn price(&self, second: u32) -> Option<i64> {
        assert_eq!(self.kind, Kind::Price, "a price read from a quantity lane");
        self.word(second).map(i64::from_le_bytes)
    }

    pub(super) fn quantity(&self, second: u32) -> Option<u64> {
        assert_eq!(
            self.kind,
            Kind::Quantity,
            "a quantity read from a price lane"
        );
        self.word(second).map(u64::from_le_bytes)
    }

    fn word(&self, second: u32) -> Option<[u8; 8]> {
        assert!(
            second < self.seconds,
            "second {second} is outside a block of {} seconds",
            self.seconds
        );
        let physical = self.first + second as usize * self.stride;
        let offset = self.mask_len + physical * 8;
        (self.raw[physical / 8] & (1 << (physical % 8)) != 0)
            .then(|| array(&self.raw[offset..offset + 8]))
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
