use super::*;
use crate::replay::whatif::installed::tests::{Ready, rows};
use crate::replay::whatif::whatif_days::LATER;
use crate::replay::whatif::whatif_world::World;
use tempfile::TempDir;
use time::macros::date;

const LOCKED: Date = date!(2026 - 12 - 17);

struct Scanned {
    ready: Ready,
    data: TempDir,
}

impl Scanned {
    fn new() -> Self {
        Self {
            ready: Ready::new(World::after_the_lock()),
            data: tempfile::tempdir().unwrap(),
        }
    }

    fn by(&self, installed: &Installed) -> Value {
        let going_on = AtomicBool::new(false);
        write(self.data.path(), (installed, &rows()), &going_on)
    }

    fn again(&self) -> Value {
        self.by(&self.ready.installed)
    }

    fn chain(&self, date: Date) -> std::path::PathBuf {
        let file = format!("1MIN/CHAIN/NSE/NIFTY/{}/{date}.bin.zst", date.year());
        self.ready.world.candles().join(file)
    }

    fn file(&self) -> std::path::PathBuf {
        watch_file(self.data.path(), self.ready.installed.ground.index())
    }

    fn rows(&self) -> Vec<Watched> {
        read_watched(&self.file()).unwrap()
    }

    fn band(&self) -> std::path::PathBuf {
        band_file(self.data.path(), self.ready.installed.ground.index())
    }

    fn straddles(&self) -> Vec<BandDay> {
        read_watched(&self.band()).unwrap()
    }
}

fn names(days: &[(Date, Date)]) -> Value {
    let days = days.iter().map(|(date, _)| date.to_string());
    json!(days.collect::<Vec<String>>())
}

#[test]
fn a_new_day_is_counted_once_and_no_locked_day_is_ever_read() {
    let scanned = Scanned::new();
    let torn = LATER[2].0;
    let whole = std::fs::read(scanned.chain(torn)).unwrap();
    std::fs::write(scanned.chain(torn), b"torn").unwrap();
    std::fs::write(scanned.chain(LOCKED), b"no option of it is ever read").unwrap();
    let first = scanned.again();
    let others = [&LATER[..2], &LATER[3..]].concat();
    assert_eq!(
        (&first["added"], &first["days"]),
        (&names(&others), &json!(4))
    );
    let left_out = first["left_out"].as_array().unwrap();
    assert_eq!(
        (left_out.len(), &left_out[0]["dates"]),
        (1, &names(&LATER[2..3]))
    );

    std::fs::write(scanned.chain(torn), whole).unwrap();
    let second = scanned.again();
    assert_eq!(
        (&second["added"], &second["days"]),
        (&names(&LATER[2..3]), &json!(5))
    );
    let held = scanned.rows();
    assert_eq!(held.len(), LATER.len() * 11);
    assert!(held.is_sorted_by_key(|row| (row.date, row.start)));
    let version = scanned.ready.installed.version();
    assert!(
        held.iter()
            .all(|row| row.under.version == version && row.found.is_ok())
    );

    std::fs::write(scanned.chain(LATER[0].0), b"another file").unwrap();
    let third = scanned.again();
    assert_eq!(third["written_again"], names(&LATER[..1]));
    assert_eq!((&third["added"], &third["days"]), (&json!([]), &json!(5)));
    assert_eq!(scanned.rows(), held);
}

#[test]
fn another_rule_begins_its_own_count_beside_the_first() {
    let mut scanned = Scanned::new();
    for (date, _) in &LATER[1..] {
        std::fs::remove_file(scanned.chain(*date)).unwrap();
    }
    assert_eq!(scanned.again()["days"], json!(1));
    let first = scanned.rows();
    let mut another = Arc::into_inner(std::mem::replace(
        &mut scanned.ready.installed,
        Ready::shared().installed.clone(),
    ))
    .unwrap();
    another.rule_sha256 = "another".to_string();
    let told = scanned.by(&another);
    assert_eq!(
        (&told["added"], &told["days"]),
        (&names(&LATER[..1]), &json!(1))
    );
    let both = scanned.rows();
    let of = |version: &str| {
        let its = both.iter().filter(|row| row.under.version == version);
        its.cloned().collect::<Vec<Watched>>()
    };
    assert_eq!(of(&first[0].under.version), first);
    assert_eq!(of(&another.version()).len(), 11);
}

#[test]
fn a_scan_that_stops_adds_nothing_and_a_torn_file_is_left_as_it_is() {
    let scanned = Scanned::new();
    let stopped = AtomicBool::new(true);
    let of = (&*scanned.ready.installed, &rows());
    let told = write(scanned.data.path(), of, &stopped);
    assert_eq!((&told["added"], &told["days"]), (&json!([]), &json!(0)));
    assert!(!scanned.file().exists());
    std::fs::create_dir_all(scanned.file().parent().unwrap()).unwrap();
    std::fs::write(scanned.file(), b"torn").unwrap();
    let told = scanned.again();
    assert!(told["error"].as_str().unwrap().contains("NIFTY.parquet"));
    assert_eq!(told["straddle_band"]["days"], json!(5));
    assert_eq!(std::fs::read(scanned.file()).unwrap(), b"torn");
}

#[test]
fn the_straddle_is_counted_once_a_day_on_the_last_two_days_and_the_others_say_why_not() {
    let scanned = Scanned::new();
    std::fs::write(scanned.chain(LOCKED), b"no option of it is ever read").unwrap();
    let told = &scanned.again()["straddle_band"];
    assert_eq!((&told["added"], &told["days"]), (&names(&LATER), &json!(5)));
    let held = scanned.straddles();
    let days: Vec<(Date, bool)> = held
        .iter()
        .map(|row| (row.date, row.found.is_ok()))
        .collect();
    let near = |(date, expiry): &(Date, Date)| (*date, (*expiry - *date).whole_days() <= 1);
    assert_eq!(days, LATER.iter().map(near).collect::<Vec<(Date, bool)>>());
    assert!(days.iter().any(|(_, is_counted)| !is_counted));
    let version = scanned.ready.installed.version();
    assert!(held.iter().all(|row| row.under.version == version));
    let again = &scanned.again()["straddle_band"];
    assert_eq!((&again["added"], &again["days"]), (&json!([]), &json!(5)));
    assert_eq!(scanned.straddles(), held);
}

#[test]
fn a_file_that_an_older_release_wrote_goes_on_and_its_days_get_their_straddle() {
    let scanned = Scanned::new();
    scanned.again();
    let (rows, straddles) = (scanned.rows(), scanned.straddles());
    std::fs::remove_file(scanned.band()).unwrap();
    let told = scanned.again();
    assert_eq!((&told["added"], &told["days"]), (&json!([]), &json!(5)));
    assert_eq!(told["straddle_band"]["added"], names(&LATER));
    assert_eq!((scanned.rows(), scanned.straddles()), (rows, straddles));

    std::fs::write(scanned.band(), b"torn").unwrap();
    std::fs::remove_file(scanned.file()).unwrap();
    let told = scanned.again();
    assert_eq!(told["days"], json!(5));
    let error = told["straddle_band"]["error"].as_str().unwrap();
    assert!(error.contains("straddle/NIFTY.parquet"), "{error}");
    assert_eq!(std::fs::read(scanned.band()).unwrap(), b"torn");
}
