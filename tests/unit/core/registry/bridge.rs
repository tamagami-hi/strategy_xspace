use super::{registry_key, stored_id};
use crate::archive::support::fixtures;
use crate::backtest::support::golden::key_text;
use crate::instrument::InstrumentKey;
use crate::registry::log::read_log;
use crate::registry::table::Registry;
use std::fs;

fn golden_registries() -> Vec<Registry> {
    let folder = fixtures().join("registry");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("registry.v1") && name.ends_with(".log"))
        .collect();
    names.sort();
    names
        .iter()
        .map(|name| read_log(&fs::read(folder.join(name)).unwrap()).registry)
        .collect()
}

#[test]
fn every_fixture_key_maps_to_the_registry_key_spelled_the_same() {
    let listed = fs::read_to_string(fixtures().join("keys").join("fixture_keys.txt")).unwrap();
    let registries = golden_registries();
    let ids = registries
        .iter()
        .flat_map(|registry| registry.keys().map(move |(id, _)| (registry, id)));
    let mut checked = 0;
    for (line, (registry, id)) in listed.lines().zip(ids) {
        let key = InstrumentKey::parse(line).unwrap();
        let mapped = registry_key(&key).unwrap_or_else(|| panic!("{line} has no registry key"));
        assert_eq!(key_text(&mapped), line);
        assert_eq!(stored_id(registry, &key), Some(id), "{line}");
        checked += 1;
    }
    assert_eq!(checked, listed.lines().count());
    assert!(checked > 1_700, "{checked}");
}
