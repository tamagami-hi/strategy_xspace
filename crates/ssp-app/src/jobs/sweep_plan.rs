use aws_lc_rs::digest::{SHA256, digest};
use serde_json::Value;
use ssp_core::spec::document::{Document, Parameter, StrategyType};
use ssp_core::spec::values::{ParamValue, ParamValues};
use ssp_core::sweep::declared::declared;
use ssp_core::sweep::draw::random_draw;
use ssp_core::sweep::error::SweepError;
use ssp_core::sweep::grid::{Declared, grid};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub const GRID: &str = "grid";
pub const RANDOM: &str = "random";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Search<'a> {
    pub search: &'a str,
    pub samples: Option<usize>,
    pub seed: Option<u64>,
    pub most: usize,
}

pub fn derived_seed(sweep: Uuid) -> u64 {
    let hashed = digest(&SHA256, sweep.to_string().as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&hashed.as_ref()[..8]);
    u64::from_be_bytes(first)
}

fn named_under(node: &Value, names: &mut BTreeSet<String>) {
    match node {
        Value::Array(items) => items.iter().for_each(|item| named_under(item, names)),
        Value::Object(members) => match members.get("param").and_then(Value::as_str) {
            Some(name) => {
                names.insert(name.to_string());
            }
            None => members.values().for_each(|item| named_under(item, names)),
        },
        _ => {}
    }
}

fn held_at_their_value(document: &Document, spec: &Value) -> BTreeSet<String> {
    let mut held = BTreeSet::new();
    if matches!(document.strategy_type, StrategyType::Intraday) {
        named_under(&spec["filters"], &mut held);
        named_under(&spec["slippage"], &mut held);
    }
    held
}

fn swept(document: &Document, spec: &Value) -> BTreeMap<String, Parameter> {
    let held = held_at_their_value(document, spec);
    let free = document.parameters.iter();
    let kept = free.filter(|(name, _)| !held.contains(*name));
    kept.map(|(name, parameter)| (name.clone(), parameter.clone()))
        .collect()
}

pub fn declared_values(
    document: &Document,
    spec: &Value,
    most: usize,
) -> Result<Vec<Declared<ParamValue>>, SweepError> {
    declared(&swept(document, spec), most)
}

pub fn combinations(
    declared: &[Declared<ParamValue>],
    search: Search<'_>,
) -> Result<Vec<ParamValues>, SweepError> {
    match (search.search, search.samples, search.seed) {
        (RANDOM, Some(samples), Some(seed)) => random_draw(declared, samples, seed, search.most),
        (RANDOM, _, _) => Err(SweepError::NoSamples),
        _ => grid(declared, search.most),
    }
}
