use super::error::SweepError;
use super::grid::Declared;
use super::values::expand_range;
use crate::spec::document::{Parameter, Sweep};
use crate::spec::values::ParamValue;
use std::collections::BTreeMap;

fn number(value: &ParamValue) -> Result<&str, SweepError> {
    match value {
        ParamValue::Number(text) => Ok(text),
        ParamValue::Text(text) => Err(SweepError::NotDecimal(text.clone())),
    }
}

fn values_of(sweep: &Sweep, most: usize) -> Result<Vec<ParamValue>, SweepError> {
    match sweep {
        Sweep::Values { values } => Ok(values.clone()),
        Sweep::Range { from, to, step } => {
            let expanded = expand_range(number(from)?, number(to)?, number(step)?, most)?;
            Ok(expanded.into_iter().map(ParamValue::Number).collect())
        }
    }
}

pub fn declared(
    parameters: &BTreeMap<String, Parameter>,
    most: usize,
) -> Result<Vec<Declared<ParamValue>>, SweepError> {
    parameters
        .iter()
        .filter_map(|(name, parameter)| parameter.sweep.as_ref().map(|sweep| (name, sweep)))
        .map(|(name, sweep)| {
            Ok(Declared {
                name: name.clone(),
                values: values_of(sweep, most)?,
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/declared.rs"]
mod tests;
