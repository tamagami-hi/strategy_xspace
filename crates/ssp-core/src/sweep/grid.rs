use super::error::SweepError;
use std::collections::BTreeMap;

pub type Combination<T> = BTreeMap<String, T>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared<T> {
    pub name: String,
    pub values: Vec<T>,
}

pub fn select<T: Clone>(
    declared: &[Declared<T>],
    names: &[String],
) -> Result<Vec<Declared<T>>, SweepError> {
    let is_declared = |name: &&String| declared.iter().any(|one| one.name == **name);
    if let Some(unknown) = names.iter().find(|name| !is_declared(name)) {
        return Err(SweepError::Undeclared(unknown.clone()));
    }
    let named = declared.iter().filter(|one| names.contains(&one.name));
    Ok(named.cloned().collect())
}

pub fn combinations<T: PartialEq>(declared: &[Declared<T>]) -> Result<u128, SweepError> {
    if declared.is_empty() {
        return Err(SweepError::NoParameters);
    }
    declared.iter().try_fold(1u128, |total, one| {
        check_values(one)?;
        Ok(total.saturating_mul(one.values.len() as u128))
    })
}

pub fn grid<T: Clone + PartialEq>(
    declared: &[Declared<T>],
    most: usize,
) -> Result<Vec<Combination<T>>, SweepError> {
    let found = combinations(declared)?;
    if found > most as u128 {
        return Err(SweepError::TooMany { found, limit: most });
    }
    let at = |index: u128| chosen(declared, &picks_at(declared, index));
    Ok((0..found).map(at).collect())
}

pub(super) fn chosen<T: Clone>(declared: &[Declared<T>], picks: &[usize]) -> Combination<T> {
    declared
        .iter()
        .zip(picks)
        .map(|(one, pick)| (one.name.clone(), one.values[*pick].clone()))
        .collect()
}

fn check_values<T: PartialEq>(one: &Declared<T>) -> Result<(), SweepError> {
    if one.values.is_empty() {
        return Err(SweepError::NoValues(one.name.clone()));
    }
    let repeats = |(place, value): (usize, &T)| one.values[..place].contains(value);
    if one.values.iter().enumerate().any(repeats) {
        return Err(SweepError::RepeatedValue(one.name.clone()));
    }
    Ok(())
}

fn picks_at<T>(declared: &[Declared<T>], index: u128) -> Vec<usize> {
    let mut rest = index;
    let mut picks = vec![0; declared.len()];
    for (slot, one) in picks.iter_mut().zip(declared).rev() {
        let count = one.values.len() as u128;
        *slot = (rest % count) as usize;
        rest /= count;
    }
    picks
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/grid.rs"]
mod tests;
