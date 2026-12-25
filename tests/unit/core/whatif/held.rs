use super::*;
use crate::archive::source::opens;
use crate::candles::support::{candle_fixtures, copied};
use crate::whatif::clock::{LeastDays, NoClock};
use crate::whatif::judge::{Judged, NoDay};
use crate::whatif::lock::{Asked, Question, open};
use crate::whatif::quotes::tests::examples;
use crate::whatif::rule::tests::chosen;
use crate::whatif::spot::tests::sessions;
use std::collections::BTreeSet;
use std::path::Path;
use time::macros::{date, datetime};

const LEAST: LeastDays = LeastDays {
    usual: 3,
    auctions: 3,
};

fn what_if() -> PathBuf {
    candle_fixtures().join("WHATIF")
}

struct Rows {
    sessions: Vec<SessionRow>,
    rates: Vec<RiskFreeRateRow>,
}

fn rows() -> Rows {
    Rows {
        sessions: sessions(),
        rates: vec![RiskFreeRateRow {
            id: 1,
            effective_from: date!(2010 - 01 - 01),
            rate_ppb: 60_000_000,
        }],
    }
}

impl Rows {
    fn held(&self, root: &Path, index: Index) -> Held<'_> {
        let tables = Tables {
            sessions: &self.sessions,
            rates: &self.rates,
            holidays: &[],
        };
        Held::read(root.to_path_buf(), index, tables, LEAST, 2).unwrap()
    }
}

fn dates<D: ChainPermit>(listing: &Listing<D>) -> Vec<Date> {
    listing.days.iter().map(Permit::date).collect()
}

#[test]
fn the_free_days_are_listed_and_a_locked_file_is_never_opened() {
    let root = copied(&what_if());
    let rows = rows();
    let held = rows.held(root.path(), Index::Nifty);
    let listing = held.free_days();
    assert_eq!(
        dates(&listing),
        [
            date!(2020 - 12 - 29),
            date!(2020 - 12 - 30),
            date!(2020 - 12 - 31),
            date!(2021 - 01 - 05),
            date!(2021 - 01 - 06),
            date!(2021 - 01 - 07),
            date!(2025 - 01 - 02),
        ]
    );
    let left: Vec<usize> = listing.days.iter().map(|day| day.day().days_left).collect();
    assert_eq!(left, [2, 1, 0, 2, 1, 0, 0]);
    let first = held.judged(&listing.days[0]).unwrap();
    assert_eq!(first.minutes.within(0, u64::MAX).count(), 375);
    held.inputs(&listing.days);
    let locked = opens::take(root.path())
        .into_keys()
        .filter(|path| path.to_string_lossy().contains("/2024-"));
    assert_eq!(locked.count(), 0);
}

#[test]
fn the_clock_learns_from_every_free_index_day_with_vix_of_the_evening_before() {
    let rows = rows();
    let held = rows.held(&what_if(), Index::Nifty);
    assert_eq!(held.days_of_the_clock(), 13 + 3);
    let without: Vec<(Date, &str)> = held
        .clock_left_out
        .iter()
        .map(|(date, reason)| (*date, reason.as_str()))
        .collect();
    assert_eq!(
        without,
        [
            (date!(2020 - 12 - 21), "no_vix"),
            (date!(2025 - 01 - 01), "no_vix"),
        ]
    );
    let days = held.free_days().days;
    let read = |at: usize| held.judged(&days[at]);
    for (at, vix) in [(0, 14.0), (3, 13.0), (6, 14.0)] {
        let judged = read(at).unwrap();
        assert_eq!(judged.vix, vix, "{:?}", judged.day);
        assert!(judged.cut(judged.hours.open + 300).is_ok());
    }
    let strict = Tables {
        sessions: &rows.sessions,
        rates: &rows.rates,
        holidays: &[],
    };
    let five = LeastDays { usual: 5, ..LEAST };
    let strict = Held::read(what_if(), Index::Nifty, strict, five, 1).unwrap();
    let few = Judged::read(*days[0].day(), &[], &strict.known());
    assert_eq!(few.unwrap_err(), NoDay::Clock(NoClock::FewDays));
}

fn spot_from(date: Date, minutes: u64) -> Spot {
    let hours = Hours::of(&sessions(), Index::Nifty, date).unwrap();
    Spot {
        minutes: Ok(Minutes::of_closes(
            (1..=minutes).map(|at| (hours.open + 60 * at, 14_000.0)),
        )),
        vix: Some(14.0),
        files: Vec::new(),
    }
}

#[test]
fn an_evening_session_of_an_hour_teaches_the_clock_nothing() {
    let spot = |minutes| spot_from(date!(2021 - 01 - 05), minutes);
    let rows = rows();
    let tables = Tables {
        sessions: &rows.sessions,
        rates: &rows.rates,
        holidays: &[],
    };
    let evening = spot(375);
    let evening = Some((date!(2021 - 01 - 04), &evening));
    let past = |minutes| spot(minutes).past_day(date!(2021 - 01 - 05), evening, tables);
    assert!(past(375).is_ok());
    assert_eq!(past(60).unwrap_err(), "short_session");
    let august = date!(2026 - 08 - 04);
    let day = spot_from(august, 375).past_day(august, evening, tables);
    assert_eq!(day.unwrap().auction, Some(0.0));
}

#[test]
fn a_file_that_cannot_be_read_is_left_out_by_its_kind() {
    let root = copied(&what_if());
    let chain = root
        .path()
        .join("1MIN/CHAIN/NSE/NIFTY/2020/2020-12-30.bin.zst");
    std::fs::write(&chain, b"not a chain").unwrap();
    let vix = root
        .path()
        .join("1MIN/INDEX/NSE/INDIAVIX/2020/2020-12-22.bin.zst");
    std::fs::remove_file(vix).unwrap();
    let rows = rows();
    let held = rows.held(root.path(), Index::Nifty);
    let listing = held.free_days();
    assert_eq!(listing.days.len(), 6);
    assert_eq!(
        listing.left_out,
        [(date!(2020 - 12 - 30), NotListed::NoExpiry)]
    );
    assert!(
        held.clock_left_out
            .contains(&(date!(2020 - 12 - 23), "no_vix".to_string()))
    );
}

#[test]
fn an_opened_question_reads_its_own_days_and_their_evenings() {
    let rows = rows();
    let mut held = rows.held(&what_if(), Index::Nifty);
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("rule.json"), b"{}").unwrap();
    let asked = Asked {
        at: datetime!(2026-12-27 10:00 +5:30),
        commit: "26f8afb".to_string(),
        marks_sha256: "ab".to_string(),
    };
    let opened = open(Question::Rule2024, asked, folder.path()).unwrap();
    let listing = held.opened_days(&opened);
    assert_eq!(
        dates(&listing),
        [date!(2024 - 01 - 03), date!(2024 - 01 - 04)]
    );
    let read = |held: &Held<'_>, at: usize| held.judged(&listing.days[at]);
    assert_eq!(read(&held, 1).unwrap_err(), "no_vix");
    let clock_days = held.days_of_the_clock();
    held.read_evenings(&listing.days, 2);
    assert_eq!(read(&held, 1).unwrap().vix, 15.0);
    assert_eq!(read(&held, 0).unwrap_err(), "no_vix");
    assert_eq!(held.days_of_the_clock(), clock_days);
}

#[test]
fn a_quoted_day_is_judged_on_the_middle_of_a_narrow_bid_and_ask() {
    let rows = rows();
    let held = rows.held(&what_if(), Index::Nifty);
    let mut held = held.with_quotes(examples()).unwrap();
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("rule.json"), b"{}").unwrap();
    let asked = Asked {
        at: datetime!(2026-12-27 10:00 +5:30),
        commit: "26f8afb".to_string(),
        marks_sha256: "ab".to_string(),
    };
    let opened = open(Question::RuleQuotes, asked, folder.path()).unwrap();
    let listing = held.opened_days(&opened);
    assert_eq!(listing.days.len(), 7);
    let monday = listing
        .days
        .iter()
        .find(|day| Permit::date(*day) == date!(2026 - 10 - 26))
        .unwrap();
    assert_eq!(held.quoted(monday).unwrap_err(), "no_vix");
    held.read_evenings(&listing.days, 2);
    let judged = held.quoted(monday).unwrap();
    let end = judged.hours.open + 10 * 60;
    let prices = judged.prices(end).unwrap();
    let at = prices.strikes.iter().position(|strike| *strike == 25_000.0);
    assert_eq!(prices.calls[at.unwrap()], Some(91.40));
    assert_eq!(prices.puts[at.unwrap()], Some(106.10));
    let cut = judged.cut(end).unwrap();
    assert_eq!(cut.moment.index, 24_958.50);
    assert!((cut.forward - 24_985.3).abs() < 0.1, "{}", cut.forward);
    let traded = held.judged(monday);
    assert!(traded.is_err(), "no candle of that day's options is held");
    let days = std::slice::from_ref(monday);
    let (quoted, index_alone) = (held.quoted_inputs(days), held.quoted_inputs(&days[..0]));
    assert_eq!(quoted.files, index_alone.files + 1);
}

#[test]
fn a_day_is_not_ready_when_too_few_days_or_auctions_stand_before_it() {
    let rows = rows();
    let ready = |least| {
        let tables = Tables {
            sessions: &rows.sessions,
            rates: &rows.rates,
            holidays: &[],
        };
        let held = Held::read(what_if(), Index::Nifty, tables, least, 1).unwrap();
        let held = held.with_quotes(examples()).unwrap();
        let mut rule = chosen();
        rule.years.iter_mut().for_each(|dials| dials.year += 4);
        let found = held.ready(Question::RuleQuotes, &rule);
        let reasons = found.not_ready.into_iter().map(|(_, reason)| reason);
        (found.ready, reasons.collect::<BTreeSet<String>>())
    };
    let only = |reason: &str| BTreeSet::from([reason.to_string()]);
    assert_eq!(ready(LEAST), (5, only("no_vix")));
    let auctions = 4;
    let few = ready(LeastDays { auctions, ..LEAST });
    assert_eq!(few, (0, only("no_auction_weight")));
    let few = ready(LeastDays { usual: 17, ..LEAST });
    assert_eq!(few, (0, only("few_past_days")));
}

#[test]
fn the_inputs_have_one_checksum_over_names_and_sizes() {
    let root = copied(&what_if());
    let rows = rows();
    let of = |root: &Path| {
        let held = rows.held(root, Index::Nifty);
        let days = held.free_days().days;
        held.inputs(&days)
    };
    let whole = of(root.path());
    assert_eq!(whole.files, 7 + 2 * 18);
    assert!(whole.bytes > 100_000);
    assert_eq!(whole, of(&what_if()));
    let chain = root
        .path()
        .join("1MIN/CHAIN/NSE/NIFTY/2020/2020-12-30.bin.zst");
    let mut longer = std::fs::read(&chain).unwrap();
    longer.push(0);
    std::fs::write(&chain, longer).unwrap();
    assert_ne!(of(root.path()).sha256, whole.sha256);
}
