use super::*;
use crate::backtest::support::{lot_sizes, sessions};
use crate::candles::names::Timeframe;
use crate::candles::support::candle_fixtures;
use crate::costs::support::seeded_charges;
use crate::tables::LotSizeRow;
use time::macros::date;

fn run_week() -> std::path::PathBuf {
    candle_fixtures().join("RUN")
}

fn entry(lots: &[LotSizeRow], name: &str, from: Date, to: Date) -> UnderlyingEntry {
    let root = run_week();
    let (sessions, charges) = (sessions(), seeded_charges().to_vec());
    let inputs = CandleInputs {
        root: &root,
        timeframe: Timeframe::MINUTE,
        lot_sizes: lots,
        charges: &charges,
        sessions: &sessions,
        expiries: &ReadExpiry,
    };
    let query = Query {
        from: Some(from),
        to: Some(to),
        include_untrusted_days: false,
    };
    let catalogue = candle_catalogue(&inputs, Underlying::from_name(name).unwrap(), &query, 7);
    assert_eq!(catalogue.as_of_ts, 7);
    let range = catalogue.range.as_ref().unwrap();
    assert_eq!(
        (range.from.as_deref(), range.to.as_deref()),
        (
            Some(from.to_string().as_str()),
            Some(to.to_string().as_str())
        )
    );
    catalogue.underlyings.into_iter().next().unwrap()
}

fn codes(entry: &UnderlyingEntry) -> Vec<(&'static str, Option<&str>)> {
    entry.instruments[0]
        .reasons
        .as_ref()
        .unwrap()
        .iter()
        .map(|reason| (reason.code, reason.fields.get("expiry").map(String::as_str)))
        .collect()
}

#[test]
fn a_chain_week_with_its_rows_is_backtestable_on_its_chain_days() {
    let found = entry(
        &lot_sizes(),
        "NIFTY",
        date!(2026 - 07 - 27),
        date!(2026 - 07 - 31),
    );
    let options = &found.instruments[0];
    assert!(found.backtestable && options.backtestable == Some(true));
    assert_eq!(
        (options.instrument, options.source.as_str(), options.days),
        ("options", "1MIN/CHAIN/NIFTY", 5)
    );
    assert_eq!(
        (options.first_date.as_deref(), options.last_date.as_deref()),
        (Some("2026-07-27"), Some("2026-07-31"))
    );
    assert_eq!(
        (found.exchange, found.derivatives_segment),
        (Some("NSE"), Some("NFO"))
    );
    assert_eq!(found.minute_instruments, ["options"]);
}

#[test]
fn a_chain_expiry_before_the_first_lot_row_takes_that_row_s_lot_by_name() {
    let later = [LotSizeRow {
        first_expiry: date!(2026 - 08 - 04),
        ..lot_sizes()[1].clone()
    }];
    let found = entry(
        &later,
        "NIFTY",
        date!(2026 - 07 - 27),
        date!(2026 - 07 - 31),
    );
    assert!(found.backtestable);
    assert_eq!(codes(&found), []);
    let lots = &found.instruments[0].stand_ins.lot_sizes;
    let expiry = date!(2026 - 07 - 28);
    let named: Vec<_> = lots
        .iter()
        .map(|lot| (lot.row, lot.lot_size, lot.first_expiry, lot.from, lot.to))
        .collect();
    assert_eq!(named, [(2, 65, date!(2026 - 08 - 04), expiry, expiry)]);
    assert_eq!(found.instruments[0].stand_ins.charges, []);
    let after = entry(
        &later,
        "NIFTY",
        date!(2026 - 07 - 29),
        date!(2026 - 07 - 31),
    );
    assert!(after.backtestable && after.instruments[0].stand_ins.is_empty());
}

#[test]
fn a_chain_expiry_with_no_lot_row_to_take_is_refused() {
    let none = entry(&[], "NIFTY", date!(2026 - 07 - 27), date!(2026 - 07 - 31));
    assert!(!none.backtestable);
    assert_eq!(codes(&none), [("no_lot_size", Some("2026-07-28"))]);
    assert!(none.instruments[0].stand_ins.is_empty());
}

#[test]
fn a_range_without_a_chain_day_has_no_days() {
    let found = entry(
        &lot_sizes(),
        "NIFTY",
        date!(2026 - 08 - 01),
        date!(2026 - 08 - 02),
    );
    assert_eq!(codes(&found), [("no_days", None)]);
    assert_eq!(found.instruments[0].days, 0);
}

#[test]
fn an_index_with_no_exchange_is_unclassified() {
    let found = entry(
        &lot_sizes(),
        "NIFTY100",
        date!(2026 - 07 - 27),
        date!(2026 - 07 - 31),
    );
    assert_eq!(codes(&found), [("unclassified", None)]);
    assert_eq!(found.reasons[0].code, "unclassified");
}

#[test]
fn a_coarse_timeframe_counts_the_days_held_only_at_one_minute_whose_bars_are_built() {
    let root = candle_fixtures().join("RUN_5M");
    let (lots, sessions, charges) = (lot_sizes(), sessions(), seeded_charges().to_vec());
    let at = |minutes: u32| CandleInputs {
        root: &root,
        timeframe: Timeframe::of_minutes(minutes).unwrap(),
        lot_sizes: &lots,
        charges: &charges,
        sessions: &sessions,
        expiries: &ReadExpiry,
    };
    let query = Query {
        from: Some(date!(2026 - 07 - 24)),
        to: Some(date!(2026 - 07 - 27)),
        include_untrusted_days: false,
    };
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let days = |minutes: u32| {
        let found = candle_catalogue(&at(minutes), nifty, &query, 0);
        let options = &found.underlyings[0].instruments[0];
        assert_eq!(options.backtestable, Some(true), "{:?}", options.reasons);
        (
            options.days,
            options.first_date.clone(),
            options.last_date.clone(),
        )
    };
    let both = (2, Some("2026-07-24".into()), Some("2026-07-27".into()));
    assert_eq!(days(5), both);
    assert_eq!(
        days(60),
        (1, Some("2026-07-27".into()), Some("2026-07-27".into()))
    );
    assert_eq!(
        days(1),
        (1, Some("2026-07-27".into()), Some("2026-07-27".into()))
    );
}

#[derive(Debug, Default)]
struct Kept {
    read: std::sync::Mutex<std::collections::BTreeMap<Place, Option<Date>>>,
}

impl ChainExpiry for Kept {
    fn expiry(&self, root: &Path, place: &Place) -> Option<Date> {
        let mut read = self.read.lock().unwrap();
        *read
            .entry(place.clone())
            .or_insert_with(|| ReadExpiry.expiry(root, place))
    }
}

#[test]
fn a_catalogue_built_twice_with_kept_expiries_reads_each_header_once() {
    use crate::archive::source::opens::take;
    use crate::candles::support::copied;
    let root = copied(&run_week());
    let (sessions, charges, lots) = (sessions(), seeded_charges().to_vec(), lot_sizes());
    let kept = Kept::default();
    let inputs = CandleInputs {
        root: root.path(),
        timeframe: Timeframe::MINUTE,
        lot_sizes: &lots,
        charges: &charges,
        sessions: &sessions,
        expiries: &kept,
    };
    let query = Query {
        from: Some(date!(2026 - 07 - 27)),
        to: Some(date!(2026 - 07 - 31)),
        include_untrusted_days: false,
    };
    let nifty = Underlying::from_name("NIFTY").unwrap();
    take(root.path());
    let first = candle_catalogue(&inputs, nifty, &query, 7);
    let second = candle_catalogue(&inputs, nifty, &query, 7);
    assert_eq!(first, second);
    let counts = take(root.path());
    let chains: Vec<_> = counts
        .iter()
        .filter(|(path, _)| path.starts_with("1MIN/CHAIN"))
        .collect();
    assert_eq!(chains.len(), 5, "{counts:?}");
    assert!(
        chains.iter().all(|(_, count)| count.headers == 1),
        "{counts:?}"
    );
}
