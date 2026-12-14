use crate::backtest::support::sessions;
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::margin::at::{Asked, MarginAt, margin_at};
use crate::margin::store::{Store, amounts, equity, held, kind_of, of_underlying, read_day};
use crate::margin::support::{LOT, MONTHLY, short_straddle, wings};
use crate::margin::unknown::Unknown;
use crate::margin::walk::MarginError;
use crate::results::trades::Trade;
use crate::span::name::Kind;
use crate::span::support::{BEGIN_OF_DAY, CONTRACT_ELM, DAY, call, future};
use crate::span::table::Contract;
use std::fs;
use time::macros::{date, time};
use time::{Date, Time};

const ENTRY: Time = time!(09:20);
const STRADDLE_SPAN: i64 = 15_606_500;
const STRADDLE_ELM: i64 = 6_240_000;
const CONDOR_SPAN: i64 = 9_002_500;

const ENTRY_PRICES: [i64; 4] = [30_000, 24_000, 2_000, 2_000];

fn condor(straddle_left: Option<Time>, wings_left: Option<Time>) -> Vec<Trade> {
    let legs = short_straddle().into_iter().chain(wings());
    let left = [straddle_left, straddle_left, wings_left, wings_left];
    (0..)
        .zip(legs)
        .map(|(at, (contract, quantity)): (usize, (Contract, i64))| {
            let entry = (DAY, ENTRY, ENTRY_PRICES[at]);
            let exit = left[at].map(|time| (DAY, time, 1_500));
            held(at as u32 + 1, contract, quantity, entry, exit)
        })
        .collect()
}

fn at_second(store: &Store, trades: &[Trade], date: Date, second: u64) -> MarginAt {
    let folder = store.folder();
    let sessions = sessions();
    let asked = Asked {
        kind: kind_of(trades),
        trades,
        date,
        second,
        exchange: Exchange::Nse,
        sessions: &sessions,
        holidays: &[],
        folder: &folder,
    };
    margin_at(&asked).unwrap()
}

fn at(store: &Store, trades: &[Trade], time: Time) -> MarginAt {
    at_second(store, trades, DAY, unix_second(DAY, time))
}

fn parts(margin: &MarginAt) -> [Option<i64>; 4] {
    [margin.span, margin.elm, margin.premium, margin.total]
}

fn said(margin: &MarginAt) -> Vec<String> {
    margin.unknown.iter().map(Unknown::to_string).collect()
}

fn whole_day() -> Store {
    let store = Store::new();
    store.whole_day(DAY);
    store
}

#[test]
fn at_the_run_s_peak_second_the_figure_is_the_run_s_day_figure() {
    let store = whole_day();
    let trades = condor(Some(time!(10:00:05)), Some(time!(10:00)));
    let day = read_day(&store, &trades, DAY);
    let second = day.peak_second.unwrap();
    let margin = at_second(&store, &trades, DAY, second);
    assert_eq!(parts(&margin), amounts(&day));
    assert_eq!(margin.total, Some(STRADDLE_SPAN + STRADDLE_ELM));
    assert_eq!(margin.second, second);
    assert_eq!(margin.files, day.files);
    assert!(margin.unknown.is_empty(), "{:?}", said(&margin));
}

#[test]
fn each_second_takes_the_book_open_at_it() {
    let store = whole_day();
    let trades = condor(Some(time!(10:00:05)), Some(time!(10:00)));
    let condor_held = at(&store, &trades, time!(09:30));
    let total = CONDOR_SPAN + STRADDLE_ELM;
    assert_eq!(
        parts(&condor_held),
        [CONDOR_SPAN, STRADDLE_ELM, 0, total].map(Some)
    );
    assert_eq!(
        condor_held.next_second,
        Some(unix_second(DAY, time!(10:00)))
    );
    let straddle_held = at(&store, &trades, time!(10:00:02));
    assert_eq!(straddle_held.total, Some(STRADDLE_SPAN + STRADDLE_ELM));
    assert_eq!(
        straddle_held.next_second,
        Some(unix_second(DAY, time!(10:00:05)))
    );
}

#[test]
fn with_no_position_open_the_margin_code_says_nothing_is_blocked() {
    let store = whole_day();
    let trades = condor(Some(time!(10:00:05)), Some(time!(10:00)));
    for time in [time!(09:00), time!(11:00)] {
        let margin = at(&store, &trades, time);
        assert_eq!(parts(&margin), [0, 0, 0, 0].map(Some), "{time}");
        assert!(margin.unknown.is_empty());
    }
    assert_eq!(at(&store, &trades, time!(11:00)).next_second, None);
    let nothing = at(&store, &[], time!(11:00));
    assert_eq!(parts(&nothing), [0, 0, 0, 0].map(Some));
}

#[test]
fn a_position_still_open_as_a_replay_holds_it_is_margined_as_a_run_s_is() {
    let store = whole_day();
    let open = condor(None, None);
    let margin = at(&store, &open, time!(11:00));
    let total = CONDOR_SPAN + STRADDLE_ELM;
    assert_eq!(
        parts(&margin),
        [CONDOR_SPAN, STRADDLE_ELM, 0, total].map(Some)
    );
    assert_eq!(margin.next_second, None);
}

#[test]
fn a_long_option_bought_today_blocks_its_premium() {
    let store = whole_day();
    let long = vec![held(
        1,
        call(MONTHLY, 2_550_000),
        LOT,
        (DAY, ENTRY, 2_000),
        None,
    )];
    let margin = at(&store, &long, time!(10:00));
    assert_eq!(parts(&margin), [0, 0, LOT * 2_000, LOT * 2_000].map(Some));
}

#[test]
fn a_day_with_no_file_is_unknown_and_says_why() {
    let store = Store::new();
    fs::create_dir_all(store.published()).unwrap();
    let margin = at(&store, &condor(None, None), time!(10:00));
    assert_eq!(margin.total, None);
    assert_eq!(
        said(&margin),
        ["no_file: no SPAN file was in force for NIFTY"]
    );
}

#[test]
fn an_equity_is_unknown_since_span_does_not_margin_it() {
    let store = whole_day();
    let trades = [equity(1, "M&M", (DAY, ENTRY, 300_000), None)];
    let margin = at(&store, &trades, time!(10:00));
    assert_eq!(margin.total, None);
    assert_eq!(
        said(&margin),
        ["not_in_span: M&M is an equity, which SPAN does not margin"]
    );
}

#[test]
fn a_day_with_no_session_hours_is_unknown() {
    let store = whole_day();
    let folder = store.folder();
    let trades = condor(None, None);
    let asked = Asked {
        kind: kind_of(&trades),
        trades: &trades,
        date: DAY,
        second: unix_second(DAY, time!(10:00)),
        exchange: Exchange::Nse,
        sessions: &[],
        holidays: &[],
        folder: &folder,
    };
    let margin = margin_at(&asked).unwrap();
    assert_eq!(parts(&margin), [None; 4]);
    assert_eq!(said(&margin), ["no_session: the day has no session hours"]);
}

#[test]
fn a_trade_that_names_no_contract_is_refused() {
    let store = whole_day();
    let mut trades = condor(None, None);
    trades[0].strike = None;
    let folder = store.folder();
    let sessions = sessions();
    let asked = Asked {
        kind: kind_of(&trades),
        trades: &trades,
        date: DAY,
        second: unix_second(DAY, time!(10:00)),
        exchange: Exchange::Nse,
        sessions: &sessions,
        holidays: &[],
        folder: &folder,
    };
    assert!(matches!(margin_at(&asked), Err(MarginError::Trade(1))));
}

#[test]
fn a_day_stored_only_in_part_says_so_as_the_run_s_day_does() {
    let store = whole_day();
    let trades = condor(None, None);
    let whole = at(&store, &trades, time!(10:00));
    assert!(!whole.partial);
    let folder = store.day(DAY);
    fs::rename(&folder, folder.with_file_name(format!("{DAY}.partial"))).unwrap();
    let partial = at(&store, &trades, time!(10:00));
    assert!(partial.partial);
    assert_eq!(parts(&partial), parts(&whole));
}

#[test]
fn a_stock_future_in_its_delivery_window_is_a_floor_while_it_is_held() {
    let store = Store::new();
    let before = date!(2026 - 11 - 16);
    let within = date!(2026 - 11 - 17);
    store.whole_day(before);
    let text = BEGIN_OF_DAY.replace("20261117", "20261118");
    store.span_of(
        within,
        Kind::BeginOfDay,
        "202611162225",
        "2026-11-16T22:26",
        &text,
    );
    store.contract_elm(within, CONTRACT_ELM);
    let short = |date: Date, symbol: &str| {
        let (entry, exit) = (
            (date, time!(09:20), 361_000),
            Some((date, time!(10:00), 361_000)),
        );
        vec![of_underlying(
            held(1, future(MONTHLY), -LOT, entry, exit),
            symbol,
        )]
    };
    let at_time = |date: Date, symbol: &str, time: Time| {
        at_second(&store, &short(date, symbol), date, unix_second(date, time))
    };
    let held_within = at_time(within, "M&M", time!(09:30));
    assert!(held_within.excludes_delivery_margin);
    assert!(held_within.unknown.is_empty(), "{:?}", said(&held_within));
    assert!(!at_time(within, "M&M", time!(11:00)).excludes_delivery_margin);
    assert!(!at_time(before, "M&M", time!(09:30)).excludes_delivery_margin);
    assert!(!at_time(within, "NIFTY", time!(09:30)).excludes_delivery_margin);
}
