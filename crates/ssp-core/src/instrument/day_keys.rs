use crate::instrument::key::InstrumentKey;
use std::collections::HashMap;
use std::mem::size_of;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DayKeysError {
    #[error("{key} appears twice in a source-day's key table")]
    Repeated { key: InstrumentKey },
    #[error("a source-day's key table holds more keys than a u32 numbers")]
    TooMany,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DayKeys {
    keys: Vec<InstrumentKey>,
    by_key: Vec<u32>,
}

impl DayKeys {
    pub fn from_keys(keys: Vec<InstrumentKey>) -> Result<Self, DayKeysError> {
        let count = u32::try_from(keys.len()).map_err(|_| DayKeysError::TooMany)?;
        let mut by_key: Vec<u32> = (0..count).collect();
        by_key.sort_unstable_by_key(|slot| keys[*slot as usize]);
        if let Some(pair) = by_key
            .windows(2)
            .find(|pair| keys[pair[0] as usize] == keys[pair[1] as usize])
        {
            return Err(DayKeysError::Repeated {
                key: keys[pair[0] as usize],
            });
        }
        Ok(Self { keys, by_key })
    }

    pub fn slot(&self, key: &InstrumentKey) -> Option<u32> {
        let at = self
            .by_key
            .binary_search_by(|slot| self.keys[*slot as usize].cmp(key))
            .ok()?;
        Some(self.by_key[at])
    }

    pub fn key(&self, slot: u32) -> Option<InstrumentKey> {
        self.keys.get(slot as usize).copied()
    }

    pub fn keys(&self) -> &[InstrumentKey] {
        &self.keys
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn heap_bytes(&self) -> usize {
        self.keys.capacity() * size_of::<InstrumentKey>()
            + self.by_key.capacity() * size_of::<u32>()
    }
}

#[derive(Debug, Default)]
pub struct DayKeysBuilder {
    keys: Vec<InstrumentKey>,
    slots: HashMap<InstrumentKey, u32>,
}

impl DayKeysBuilder {
    pub fn slot(&mut self, key: InstrumentKey) -> Result<u32, DayKeysError> {
        if let Some(slot) = self.slots.get(&key) {
            return Ok(*slot);
        }
        let slot = u32::try_from(self.keys.len()).map_err(|_| DayKeysError::TooMany)?;
        self.keys.push(key);
        self.slots.insert(key, slot);
        Ok(slot)
    }

    pub fn finish(self) -> DayKeys {
        DayKeys::from_keys(self.keys).expect("a builder gives each key one slot")
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/instrument/day_keys.rs"]
mod tests;
