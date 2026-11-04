use super::error::SplitError;
use std::ops::Range;

pub type TestGroups = Vec<usize>;

pub fn day_groups(days: usize, groups: usize) -> Result<Vec<Range<usize>>, SplitError> {
    if groups == 0 || groups > days {
        return Err(SplitError::GroupsAboveDays { groups, days });
    }
    let size = days / groups;
    let group_days = |group: usize| {
        let end = if group + 1 == groups {
            days
        } else {
            (group + 1) * size
        };
        group * size..end
    };
    Ok((0..groups).map(group_days).collect())
}

pub fn even_groups(days: usize, groups: usize) -> Result<Vec<Range<usize>>, SplitError> {
    if groups == 0 || groups > days {
        return Err(SplitError::GroupsAboveDays { groups, days });
    }
    let (size, extra) = (days / groups, days % groups);
    let start = |group: usize| group * size + group.min(extra);
    Ok((0..groups)
        .map(|group| start(group)..start(group + 1))
        .collect())
}

pub fn splits(
    groups: usize,
    test_groups: usize,
    most: usize,
) -> Result<Vec<TestGroups>, SplitError> {
    if test_groups == 0 || test_groups >= groups {
        return Err(SplitError::UnevenSplit {
            groups,
            test_groups,
        });
    }
    let found = choose(groups, test_groups);
    if found > most as u128 {
        return Err(SplitError::TooManySplits { found, limit: most });
    }
    let mut chosen: TestGroups = (0..test_groups).collect();
    let mut all = Vec::with_capacity(found as usize);
    loop {
        all.push(chosen.clone());
        let last_free = (0..test_groups)
            .rev()
            .find(|place| chosen[*place] < groups - test_groups + place);
        let Some(place) = last_free else {
            return Ok(all);
        };
        chosen[place] += 1;
        for later in place + 1..test_groups {
            chosen[later] = chosen[later - 1] + 1;
        }
    }
}

pub fn symmetric_splits(groups: usize, most: usize) -> Result<Vec<TestGroups>, SplitError> {
    if !groups.is_multiple_of(2) {
        return Err(SplitError::OddGroups(groups));
    }
    splits(groups, groups / 2, most)
}

pub fn path_count(groups: usize, test_groups: usize) -> u128 {
    if groups == 0 {
        return 0;
    }
    choose(groups, test_groups).saturating_mul(test_groups as u128) / groups as u128
}

pub fn path_ids(splits: &[TestGroups], groups: usize) -> Vec<Vec<usize>> {
    let mut tested = vec![0usize; groups];
    let mut next_path = |group: &usize| {
        let path = tested[*group];
        tested[*group] += 1;
        path
    };
    splits
        .iter()
        .map(|split| split.iter().map(&mut next_path).collect())
        .collect()
}

pub fn train_days(groups: &[Range<usize>], test: &[usize], embargo: usize) -> Vec<Range<usize>> {
    let end = groups.last().map_or(0, |last| last.end);
    let mut runs = Vec::new();
    let mut from = 0;
    for block in test_days(groups, test) {
        if block.start > from {
            runs.push(from..block.start);
        }
        from = from.max(block.end + embargo);
    }
    if from < end {
        runs.push(from..end);
    }
    runs
}

pub fn test_days(groups: &[Range<usize>], test: &[usize]) -> Vec<Range<usize>> {
    test.iter().map(|group| groups[*group].clone()).collect()
}

fn choose(count: usize, chosen: usize) -> u128 {
    (0..chosen as u128).fold(1, |total, step| {
        total.saturating_mul(count as u128 - step) / (step + 1)
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/groups.rs"]
mod tests;
