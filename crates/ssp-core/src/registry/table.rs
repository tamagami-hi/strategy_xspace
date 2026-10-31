use crate::registry::error::BadRecord;
use crate::registry::key::Key;
use crate::registry::record::{AttributeRecord, Batch, DayRecord, KeyRecord, Record};
use std::collections::{HashMap, HashSet};
use time::Date;

#[derive(Debug, Clone, Default)]
pub struct Registry {
    keys: Vec<Key>,
    ids: HashMap<Key, u32>,
    seen: Vec<Option<(Date, Date)>>,
    registered: HashSet<(Date, String)>,
    attributes: HashMap<(u32, String), String>,
    unfinished: Vec<AttributeRecord>,
    committed: usize,
}

impl Registry {
    pub fn assigned(&self) -> u32 {
        self.keys.len() as u32
    }

    pub fn id(&self, key: &Key) -> Option<u32> {
        self.ids.get(key).copied()
    }

    pub fn key(&self, id: u32) -> Option<&Key> {
        self.keys.get(index(id)?)
    }

    pub fn keys(&self) -> impl Iterator<Item = (u32, &Key)> + '_ {
        (1..).zip(&self.keys)
    }

    pub fn days_seen(&self, id: u32) -> Option<(Date, Date)> {
        *self.seen.get(index(id)?)?
    }

    pub fn is_registered(&self, date: Date, source: &str) -> bool {
        self.registered.contains(&(date, source.to_string()))
    }

    pub fn attribute(&self, id: u32, name: &str) -> Option<&str> {
        self.attributes
            .get(&(id, name.to_string()))
            .map(String::as_str)
    }

    pub fn apply(&mut self, record: &Record) -> Result<(), BadRecord> {
        match record {
            Record::Key(key) => self.apply_key(key),
            Record::Attribute(attribute) => self.apply_attribute(attribute),
            Record::Day(day) => self.apply_day(day),
        }
    }

    pub fn apply_batch(&mut self, batch: &Batch) -> Result<(), BadRecord> {
        for key in &batch.keys {
            self.apply_key(key)?;
        }
        for attribute in &batch.attributes {
            self.apply_attribute(attribute)?;
        }
        self.apply_day(&batch.day)
    }

    pub fn discard_unfinished(&mut self) {
        for key in self.keys.drain(self.committed..) {
            self.ids.remove(&key);
        }
        self.seen.truncate(self.committed);
        self.unfinished.clear();
    }

    fn apply_key(&mut self, record: &KeyRecord) -> Result<(), BadRecord> {
        let expected = self.assigned() + 1;
        if record.id != expected {
            return Err(BadRecord::IdOutOfOrder {
                id: record.id,
                expected,
            });
        }
        if let Some(&id) = self.ids.get(&record.key) {
            return Err(BadRecord::KeyRepeated {
                key: record.key.spelling(),
                id,
            });
        }
        self.ids.insert(record.key.clone(), record.id);
        self.keys.push(record.key.clone());
        self.seen.push(None);
        Ok(())
    }

    fn apply_attribute(&mut self, record: &AttributeRecord) -> Result<(), BadRecord> {
        self.check_assigned(record.id)?;
        self.unfinished.push(record.clone());
        Ok(())
    }

    fn apply_day(&mut self, record: &DayRecord) -> Result<(), BadRecord> {
        let day = (record.date, record.source.clone());
        if self.registered.contains(&day) {
            return Err(BadRecord::DayRepeated(day.0, day.1));
        }
        for id in &record.ids {
            self.check_assigned(*id)?;
        }
        let added = self.committed as u32 + 1..=self.assigned();
        if let Some(missing) = added
            .into_iter()
            .find(|id| record.ids.binary_search(id).is_err())
        {
            return Err(BadRecord::DayMissesId(missing));
        }
        for id in &record.ids {
            let seen = &mut self.seen[*id as usize - 1];
            *seen = Some(match *seen {
                None => (record.date, record.date),
                Some((first, last)) => (first.min(record.date), last.max(record.date)),
            });
        }
        self.registered.insert(day);
        for attribute in self.unfinished.drain(..) {
            self.attributes
                .insert((attribute.id, attribute.name), attribute.value);
        }
        self.committed = self.keys.len();
        Ok(())
    }

    fn check_assigned(&self, id: u32) -> Result<(), BadRecord> {
        if id == 0 || id > self.assigned() {
            return Err(BadRecord::UnassignedId(id));
        }
        Ok(())
    }
}

fn index(id: u32) -> Option<usize> {
    usize::try_from(id).ok()?.checked_sub(1)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/table.rs"]
mod tests;
