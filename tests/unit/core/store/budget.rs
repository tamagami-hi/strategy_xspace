use super::*;
use crate::store::manifest::tests::{LIMIT, PAYLOAD, facts, ok, source};
use crate::store::publication::{Build, Expected};
use crate::store::read::StoredSource;
use std::collections::BTreeMap;
use std::time::Duration;
use time::macros::date;

const OLD: Date = date!(2026 - 08 - 27);
const NEW: Date = date!(2026 - 10 - 29);

pub(crate) fn publish(
    cache: &Path,
    date: Date,
    id: &str,
    built_at_ms: u64,
    expected: Expected,
) -> String {
    let (_, _, archive) = facts(&date.to_string());
    let build = ok(Build::begin(cache, &archive, date, id, LIMIT));
    let mut metadata = source(&date.to_string());
    for name in ["grid.bin", "ts_ms.col", "keys.bin", "ltp.col"] {
        let file = ok(build.write_file("INDICES/NIFTY", name, PAYLOAD));
        metadata.files.insert(name.to_string(), file);
    }
    let sources = BTreeMap::from([("INDICES/NIFTY".to_string(), metadata)]);
    let day = ok(DayManifest::new(date, built_at_ms, sources));
    ok(build.publish(&day, expected)).generation
}

fn replayed(cache: &Path, date: Date, generation: &str, seconds_ago: u64) {
    let path = cache
        .join("v2")
        .join(date.to_string())
        .join(generation)
        .join(DAY_FILE);
    let moment = SystemTime::now() - Duration::from_secs(seconds_ago);
    File::open(path).unwrap().set_modified(moment).unwrap();
}

fn catalog(cache: &Path) -> Catalog {
    ok(Catalog::open(cache, LIMIT))
}

fn two_days(cache: &Path) -> (String, String) {
    let old = publish(cache, OLD, "old", 1, Expected::Absent);
    let new = publish(cache, NEW, "new", 2, Expected::Absent);
    replayed(cache, OLD, &old, 7_200);
    replayed(cache, NEW, &new, 3_600);
    (old, new)
}

fn indexed(cache: &Path, date: Date) -> bool {
    catalog(cache)
        .days()
        .unwrap()
        .iter()
        .any(|day| day.date == date)
}

#[test]
fn days_list_their_bytes_and_when_each_was_last_replayed() {
    let cache = tempfile::tempdir().unwrap();
    let (old, _) = two_days(cache.path());
    let days = ok(catalog(cache.path()).days());
    assert_eq!(days.len(), 2);
    let path = cache.path().join("v2/2026-08-27").join(&old);
    let json = fs::metadata(path.join(DAY_FILE)).unwrap();
    assert_eq!(days[0].date, OLD);
    assert_eq!(days[0].generation, old);
    assert_eq!(days[0].bytes, json.len() + 4 * PAYLOAD.len() as u64);
    assert_eq!(days[0].last_replayed_ns, modified_ns(&json).unwrap());
    assert!(days[0].last_replayed_ns < days[1].last_replayed_ns);
}

#[test]
fn within_budget_nothing_is_evicted_and_the_used_bytes_are_reported() {
    let cache = tempfile::tempdir().unwrap();
    two_days(cache.path());
    let days = ok(catalog(cache.path()).days());
    let used = days[0].bytes + days[1].bytes;
    let enforced = ok(catalog(cache.path()).enforce(used));
    assert_eq!(
        enforced,
        Enforced {
            used_bytes: used,
            ..Enforced::default()
        }
    );
}

#[test]
fn lowering_the_budget_evicts_whole_days_least_recently_replayed_first() {
    let cache = tempfile::tempdir().unwrap();
    let (old, new) = two_days(cache.path());
    let days = ok(catalog(cache.path()).days());
    let enforced = ok(catalog(cache.path()).enforce(days[1].bytes));
    assert_eq!(enforced.evicted, [OLD]);
    assert_eq!(enforced.used_bytes, days[1].bytes);
    assert!(!cache.path().join("v2/2026-08-27").exists());
    assert!(!indexed(cache.path(), OLD) && indexed(cache.path(), NEW));
    assert!(cache.path().join("v2/2026-10-29").join(&new).exists());
    assert_ne!(old, new);
    let read = fs::read(cache.path().join("v2/manifest.json")).unwrap();
    assert!(ok(Manifest::decode(&read, LIMIT)).days.len() == 1);
}

#[test]
fn a_replay_moves_a_day_behind_the_others_in_the_order() {
    let cache = tempfile::tempdir().unwrap();
    let (old, new) = two_days(cache.path());
    replayed(cache.path(), OLD, &old, 60);
    let days = ok(catalog(cache.path()).days());
    let enforced = ok(catalog(cache.path()).enforce(days[0].bytes));
    assert_eq!(enforced.evicted, [NEW]);
    assert!(!cache.path().join("v2/2026-10-29").join(new).exists());
}

fn pin_of(cache: &Path, date: Date, generation: &str) -> Pin {
    ok(Pin::take(
        &cache.join("v2").join(date.to_string()).join(generation),
    ))
}

#[test]
fn a_day_in_use_is_never_evicted_and_goes_once_released() {
    let cache = tempfile::tempdir().unwrap();
    let (old, _) = two_days(cache.path());
    let pin = pin_of(cache.path(), OLD, &old);
    let enforced = ok(catalog(cache.path()).enforce(0));
    assert_eq!(enforced.evicted, [NEW]);
    assert_eq!(enforced.pinned, [OLD]);
    assert!(enforced.used_bytes > 0);
    assert!(indexed(cache.path(), OLD));
    assert!(cache.path().join("v2/2026-08-27").join(&old).exists());
    let named = ok(catalog(cache.path()).evict(&[OLD]));
    assert_eq!(named.pinned, [OLD]);
    drop(pin);
    let enforced = ok(catalog(cache.path()).enforce(0));
    assert_eq!(enforced.evicted, [OLD]);
    assert_eq!(enforced.used_bytes, 0);
}

#[test]
fn an_eviction_in_progress_refuses_a_new_reader() {
    let cache = tempfile::tempdir().unwrap();
    let (old, _) = two_days(cache.path());
    let root = cache.path().join("v2/2026-08-27").join(&old);
    let held = exclusive(&root).unwrap().unwrap();
    assert_eq!(Pin::take(&root).unwrap_err().kind(), "changed");
    drop(held);
    assert!(Pin::take(&root).is_ok());
}

#[test]
fn a_stored_source_holds_its_pin_and_records_the_replay() {
    let cache = tempfile::tempdir().unwrap();
    let archive = crate::archive::support::fixtures().join("archive");
    let encoding = crate::store::column::Encoding {
        capacity: 1024,
        orientation: crate::store::layout::Orientation::SecurityMajor,
        codec: crate::store::codec::Codec::Lz4,
    };
    let limit = 64 * 1024 * 1024;
    crate::store::transcode::tests::publish(cache.path(), &archive, NEW, encoding, limit).unwrap();
    let day = ok(catalog(cache.path()).days()).remove(0);
    replayed(cache.path(), NEW, &day.generation, 3_600);
    let before = ok(catalog(cache.path()).days())[0].last_replayed_ns;
    let place = ok(catalog(cache.path()).locate(NEW, "INDICES/NIFTY", &archive, false)).unwrap();
    let stored = StoredSource::open(place, "INDICES/NIFTY", NEW, LIMIT).unwrap();
    assert!(ok(catalog(cache.path()).days())[0].last_replayed_ns > before);
    assert_eq!(ok(catalog(cache.path()).enforce(0)).pinned, [NEW]);
    drop(stored);
    assert_eq!(ok(catalog(cache.path()).enforce(0)).evicted, [NEW]);
}

#[test]
fn a_replaced_generation_counts_and_goes_first_unless_a_reader_holds_it() {
    let cache = tempfile::tempdir().unwrap();
    let old = publish(cache.path(), NEW, "first", 1, Expected::Absent);
    let new = publish(
        cache.path(),
        NEW,
        "second",
        2,
        Expected::Current(old.clone()),
    );
    let root = cache.path().join("v2/2026-10-29");
    let pin = pin_of(cache.path(), NEW, &old);
    let bytes = ok(catalog(cache.path()).days())[0].bytes;
    let enforced = ok(catalog(cache.path()).enforce(2 * bytes));
    assert!(enforced.evicted.is_empty());
    assert_eq!(enforced.used_bytes, 2 * bytes);
    assert!(root.join(&old).exists());
    drop(pin);
    let enforced = ok(catalog(cache.path()).enforce(bytes));
    assert!(enforced.evicted.is_empty());
    assert_eq!(enforced.used_bytes, bytes);
    assert!(!root.join(&old).exists() && root.join(&new).exists());
}

#[test]
fn unfamiliar_trees_stay_where_they_are() {
    let cache = tempfile::tempdir().unwrap();
    let generation = publish(cache.path(), NEW, "kept", 1, Expected::Absent);
    let root = cache.path().join("v2/2026-10-29");
    let stranger = root.join("not-a-generation");
    fs::create_dir(&stranger).unwrap();
    fs::write(stranger.join("note"), b"keep").unwrap();
    let forged = root.join("a".repeat(64));
    fs::create_dir(&forged).unwrap();
    fs::copy(root.join(&generation).join(DAY_FILE), forged.join(DAY_FILE)).unwrap();
    fs::copy(
        root.join(&generation).join(OWNER_FILE),
        forged.join(OWNER_FILE),
    )
    .unwrap();
    let enforced = ok(catalog(cache.path()).enforce(0));
    assert_eq!(enforced.evicted, [NEW]);
    assert!(!root.join(&generation).exists());
    assert_eq!(fs::read(stranger.join("note")).unwrap(), b"keep");
    assert!(forged.join(DAY_FILE).exists());
}

#[test]
fn eviction_of_named_days_leaves_the_others_and_a_missing_store_is_empty() {
    let cache = tempfile::tempdir().unwrap();
    assert_eq!(ok(catalog(cache.path()).enforce(0)), Enforced::default());
    assert_eq!(ok(catalog(cache.path()).evict(&[NEW])), Enforced::default());
    two_days(cache.path());
    let enforced = ok(catalog(cache.path()).evict(&[NEW]));
    assert_eq!(enforced.evicted, [NEW]);
    assert!(indexed(cache.path(), OLD) && !indexed(cache.path(), NEW));
    assert_eq!(
        enforced.used_bytes,
        ok(catalog(cache.path()).days())[0].bytes
    );
}

fn staged_by_a_dead_process(cache: &Path, tag: &str) -> PathBuf {
    let index = ok(read_index(cache, LIMIT));
    stage_index(&cache.join("v2"), &index, tag, LIMIT).unwrap()
}

#[test]
fn an_index_a_dead_process_staged_blocks_no_later_eviction_and_is_removed() {
    let cache = tempfile::tempdir().unwrap();
    two_days(cache.path());
    let eviction = staged_by_a_dead_process(cache.path(), "evict");
    let publication = staged_by_a_dead_process(cache.path(), "2026-10-29-gone");
    let stranger = cache.path().join("v2/notes.tmp");
    fs::write(&stranger, b"keep").unwrap();
    let enforced = ok(catalog(cache.path()).evict(&[OLD]));
    assert_eq!(enforced.evicted, [OLD]);
    assert!(!eviction.exists() && !publication.exists());
    let eviction = staged_by_a_dead_process(cache.path(), "evict");
    let enforced = ok(catalog(cache.path()).enforce(0));
    assert_eq!(enforced.evicted, [NEW]);
    assert!(!eviction.exists());
    assert_eq!(fs::read(stranger).unwrap(), b"keep");
}

#[test]
fn an_abandoned_build_is_discarded_and_a_live_or_unfamiliar_one_is_not() {
    let cache = tempfile::tempdir().unwrap();
    let (_, _, archive) = facts("2026-10-29");
    assert!(ok(catalog(cache.path()).discard_abandoned()).is_empty());
    drop(ok(Build::begin(cache.path(), &archive, NEW, "gone", LIMIT)));
    let live = ok(Build::begin(cache.path(), &archive, NEW, "live", LIMIT));
    let stranger = cache.path().join(".building/2026-10-29-other");
    fs::create_dir(&stranger).unwrap();
    fs::write(stranger.join("note"), b"keep").unwrap();
    assert_eq!(
        ok(catalog(cache.path()).discard_abandoned()),
        ["2026-10-29-gone"]
    );
    assert!(live.directory().exists());
    assert!(stranger.join("note").exists());
}

fn tree(at: &Path, root: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            tree(&path, root, found);
        } else {
            let name = path.strip_prefix(root).unwrap().to_path_buf();
            found.insert(name, fs::read(&path).unwrap());
        }
    }
}

#[test]
fn eviction_leaves_v1_alone() {
    let (cache, scratch) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    publish(scratch.path(), OLD, "kept", 1, Expected::Absent);
    fs::rename(scratch.path().join(VERSION_FOLDER), cache.path().join("v1")).unwrap();
    let old = cache.path().join("v1");
    let mut before = BTreeMap::new();
    tree(&old, &old, &mut before);
    assert!(before.len() > 4);
    two_days(cache.path());
    let enforced = ok(catalog(cache.path()).enforce(0));
    assert_eq!(enforced.evicted, [OLD, NEW]);
    assert_eq!(enforced.used_bytes, 0);
    let mut after = BTreeMap::new();
    tree(&old, &old, &mut after);
    assert_eq!(after, before);
}
