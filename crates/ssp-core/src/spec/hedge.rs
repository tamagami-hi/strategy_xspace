use super::document::{Action, Document, Entry, Leg};

fn entry_groups(document: &Document) -> Vec<Vec<&Leg>> {
    match &document.entry {
        Entry::ConditionSides { sides, .. } => sides
            .iter()
            .map(|side| {
                let opened = document.legs.iter();
                opened.filter(|leg| side.open.contains(&leg.id)).collect()
            })
            .collect(),
        _ => vec![document.legs.iter().collect()],
    }
}

pub fn hedges(document: &Document) -> Vec<&str> {
    let mut found: Vec<&str> = entry_groups(document)
        .into_iter()
        .filter(|group| group.iter().any(|leg| leg.action == Action::Sell))
        .flat_map(|group| {
            let bought = group.into_iter().filter(|leg| leg.action == Action::Buy);
            bought.map(|leg| leg.id.as_str()).collect::<Vec<_>>()
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

pub fn is_hedge(document: &Document, id: &str) -> bool {
    hedges(document).contains(&id)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/hedge.rs"]
mod tests;
