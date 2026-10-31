use crate::registry::record::AttributeRecord;
use crate::registry::table::Registry;
use std::collections::HashMap;
use time::Date;

pub const KITE_TOKEN: &str = "kite_token";
pub const LOT_SIZE: &str = "lot_size";

pub(crate) struct Attributes<'a> {
    registry: &'a Registry,
    date: Date,
    latest: HashMap<(u32, &'static str), String>,
    records: Vec<AttributeRecord>,
}

impl<'a> Attributes<'a> {
    pub(crate) fn new(registry: &'a Registry, date: Date) -> Self {
        Self {
            registry,
            date,
            latest: HashMap::new(),
            records: Vec::new(),
        }
    }

    pub(crate) fn see(&mut self, id: u32, name: &'static str, value: &str) {
        let last = self
            .latest
            .get(&(id, name))
            .map(String::as_str)
            .or_else(|| self.registry.attribute(id, name));
        if last == Some(value) {
            return;
        }
        self.records.push(AttributeRecord {
            id,
            name: name.to_string(),
            value: value.to_string(),
            first_date: Some(self.date),
            last_date: Some(self.date),
        });
        self.latest.insert((id, name), value.to_string());
    }

    pub(crate) fn records(self) -> Vec<AttributeRecord> {
        self.records
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/attributes.rs"]
mod tests;
