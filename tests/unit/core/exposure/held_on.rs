use super::held_on_support::{DAY, EXPIRY, armed, held, run_of, trade_of};
use super::support::{Quote, STRIKE, frame, hand_view, ms, view_day, write_day};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{day, day_identity};
use crate::backtest::support::sessions;
use crate::candles::support::candle_fixtures;
use crate::exposure::attribution::{
    AXIS_UNTRUSTED, Attribution, Given, NO_MARKET_DATA, NO_RISK_FREE_RATE, STEP_SECONDS,
};
use crate::exposure::both::Both;
use crate::exposure::day::Market;
use crate::exposure::held_on::price::{ASK, BID, CLOSE, LTP, NO_FRAME, NO_PRICE};
use crate::exposure::held_on::row::{HELD_ON_FILE, HeldOnRow};
use crate::exposure::held_on::run::HeldOnRun;
use crate::exposure::held_on::{HeldOn, HeldOnGiven};
use crate::exposure::minutes::{MinuteBasis, Mixed, NO_CANDLE_FOLDER};
use crate::exposure::rows::{ATTRIBUTION_FILE, AttributionRow};
use crate::exposure::step::ViewPart;
use crate::exposure::stored::StoredView;
use crate::exposure::walk::walk;
use crate::results::daily::DataSource;
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::results::trades::Trade;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::macros::time;

const ASK_AT_CLOSE: i64 = 10_010;
const BID_AT_CLOSE: i64 = 9_990;
const LTP_AT_CLOSE: i64 = 10_000;

fn quote(call: [i64; 3]) -> Quote {
    Quote {
        strike: STRIKE,
        call,
        put: [8_000, 7_990, 8_010],
    }
}

fn write_market(root: &Path, call_at_exit: [i64; 3]) {
    let frames = [
        frame(ms(DAY, time!(09:20)), &[quote([9_990, 9_980, 10_000])]),
        frame(ms(DAY, time!(10:00:01)), &[quote([10_400, 10_390, 10_410])]),
        frame(ms(DAY, time!(15:15:01)), &[quote(call_at_exit)]),
    ];
    write_day(root, DAY, EXPIRY, &frames);
}

fn trades(side: Side) -> Vec<Trade> {
    let mut stopped = held(
        1,
        0,
        time!(09:20),
        Some((time!(10:00:01), 10_400)),
        FillReason::StopLoss,
    );
    stopped.side = side;
    let other = held(
        2,
        1,
        time!(09:20),
        Some((time!(15:15:01), 8_000)),
        FillReason::TimeExit,
    );
    [stopped, other]
        .iter()
        .map(|leg| trade_of(leg, DAY))
        .collect()
}

fn stored_of(trades: Vec<Trade>, source: Option<DataSource>) -> StoredView {
    let mut day = view_day(DAY, Some(0));
    day.day.data_source = source;
    hand_view(trades, vec![day])
}

fn read(root: &Path, stored: &StoredView, run: &HeldOnRun) -> Vec<HeldOnRow> {
    let mut part = HeldOn::new(HeldOnGiven {
        trades: &stored.trades,
        days: &stored.days,
        run,
        kind: stored.kind,
        candle_folder: false,
    });
    let dates = part.dates();
    let source = stored.sources(root);
    walk(
        source,
        dates,
        &mut part,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    part.finish()
}

fn one(root: &Path, side: Side, fill_model: &str) -> HeldOnRow {
    let stored = stored_of(trades(side), None);
    let run = run_of(
        vec![armed(DAY, time!(10:00), 2, "ce", "stop_loss")],
        fill_model,
    );
    let rows = read(root, &stored, &run);
    assert_eq!(rows.len(), 1, "{rows:?}");
    rows[0].clone()
}

#[test]
fn a_sold_leg_is_held_to_the_ask_at_the_second_the_other_legs_exited() {
    let root = tempfile::tempdir().unwrap();
    write_market(root.path(), [LTP_AT_CLOSE, BID_AT_CLOSE, ASK_AT_CLOSE]);
    let row = one(root.path(), Side::Sell, "next_touch");
    assert_eq!(row.held_to_price, Some(ASK_AT_CLOSE));
    assert_eq!(row.price_basis.as_deref(), Some(ASK));
    assert_eq!(row.held_to_ts, Some(ms(DAY, time!(15:15:01))));
    assert_eq!((row.trade_id, row.unknown), (Some(1), None));
}

#[test]
fn a_bought_leg_is_held_to_the_bid() {
    let root = tempfile::tempdir().unwrap();
    write_market(root.path(), [LTP_AT_CLOSE, BID_AT_CLOSE, ASK_AT_CLOSE]);
    let row = one(root.path(), Side::Buy, "same_touch");
    assert_eq!(row.held_to_price, Some(BID_AT_CLOSE));
    assert_eq!(row.price_basis.as_deref(), Some(BID));
}

#[test]
fn under_the_ltp_fill_model_it_is_held_to_the_ltp() {
    let root = tempfile::tempdir().unwrap();
    write_market(root.path(), [LTP_AT_CLOSE, BID_AT_CLOSE, ASK_AT_CLOSE]);
    let row = one(root.path(), Side::Sell, "ltp");
    assert_eq!(
        (row.held_to_price, row.price_basis.as_deref()),
        (Some(LTP_AT_CLOSE), Some(LTP))
    );
}

#[test]
fn a_missing_or_crossed_touch_is_no_price() {
    for call in [
        [LTP_AT_CLOSE, BID_AT_CLOSE, 0],
        [LTP_AT_CLOSE, 10_020, 10_010],
    ] {
        let root = tempfile::tempdir().unwrap();
        write_market(root.path(), call);
        let row = one(root.path(), Side::Sell, "next_touch");
        assert_eq!(
            (row.held_to_price, row.unknown.as_deref()),
            (None, Some(NO_PRICE))
        );
    }
}

#[test]
fn no_frame_at_the_second_the_other_legs_exited_is_unknown_never_an_earlier_price() {
    let root = tempfile::tempdir().unwrap();
    let frames = [
        frame(ms(DAY, time!(09:20)), &[quote([9_990, 9_980, 10_000])]),
        frame(
            ms(DAY, time!(15:15)),
            &[quote([LTP_AT_CLOSE, BID_AT_CLOSE, ASK_AT_CLOSE])],
        ),
    ];
    write_day(root.path(), DAY, EXPIRY, &frames);
    let row = one(root.path(), Side::Sell, "next_touch");
    assert_eq!(
        (row.held_to_price, row.unknown.as_deref()),
        (None, Some(NO_FRAME))
    );
}

#[test]
fn a_day_that_will_not_open_reads_no_market_data() {
    let root = tempfile::tempdir().unwrap();
    let row = one(root.path(), Side::Sell, "next_touch");
    assert_eq!(row.held_to_ts, Some(ms(DAY, time!(15:15:01))));
    assert_eq!(row.unknown.as_deref(), Some(NO_MARKET_DATA));
}

#[test]
fn a_candle_day_without_the_candle_folder_says_so_and_opens_nothing() {
    let stored = stored_of(trades(Side::Sell), Some(DataSource::Candles));
    let run = run_of(
        vec![armed(DAY, time!(10:00), 2, "ce", "stop_loss")],
        "next_touch",
    );
    let part = HeldOn::new(HeldOnGiven {
        trades: &stored.trades,
        days: &stored.days,
        run: &run,
        kind: stored.kind,
        candle_folder: false,
    });
    assert!(part.dates().is_empty());
    let rows = part.finish();
    assert_eq!(rows[0].unknown.as_deref(), Some(NO_CANDLE_FOLDER));
}

#[test]
fn a_candle_day_is_held_to_the_close_moved_by_the_run_s_candle_slippage() {
    let monday = time::macros::date!(2026 - 07 - 27);
    let expiry = time::macros::date!(2026 - 07 - 28);
    let legs = [
        held(
            1,
            0,
            time!(09:20),
            Some((time!(09:30), 8_100)),
            FillReason::StopLoss,
        ),
        held(
            2,
            1,
            time!(09:20),
            Some((time!(10:00), 7_900)),
            FillReason::TimeExit,
        ),
    ];
    let trades = legs.iter().map(|leg| Trade {
        expiry: Some(expiry),
        ..trade_of(leg, monday)
    });
    let mut day = view_day(monday, Some(0));
    day.day.data_source = Some(DataSource::Candles);
    let stored = hand_view(trades.collect(), vec![day]);
    let run = run_of(
        vec![armed(monday, time!(09:29), 2, "ce", "stop_loss")],
        "next_bar_open",
    );
    let mut part = HeldOn::new(HeldOnGiven {
        trades: &stored.trades,
        days: &stored.days,
        run: &run,
        kind: stored.kind,
        candle_folder: true,
    });
    let empty = tempfile::tempdir().unwrap();
    let source = Mixed {
        seconds: stored.sources(empty.path()),
        minutes: Some(stored.minute_days(&candle_fixtures().join("RUN"), None)),
    };
    walk(
        source,
        part.dates(),
        &mut part,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    let row = &part.finish()[0];
    assert_eq!(row.unknown, None, "{row:?}");
    assert_eq!(
        (row.held_to_price, row.price_basis.as_deref()),
        (Some(8_000 + 50), Some(CLOSE))
    );
}

#[test]
fn an_untrusted_strike_axis_leaves_an_option_unknown() {
    let (root, underlying, untrusted) = day_identity(day("archive", "NIFTY", "2026-08-31"));
    let chain = DayColumns::open(&root, underlying, untrusted, &[]).unwrap();
    assert!(chain.axis_untrusted());
    let stamp = |frame: usize| chain.timestamp_ms(frame) as i64;
    let strike = Some(chain.strikes(0)[chain.width(0) / 2]);
    let [mut stopped, mut other] = [0, 1].map(|leg| Trade {
        leg,
        strike,
        expiry: Some(chain.expiry_date()),
        entry_ts: stamp(0),
        entry_date: untrusted,
        ..trade_of(
            &held(
                u32::from(leg) + 1,
                leg,
                time!(09:20),
                None,
                FillReason::TimeExit,
            ),
            DAY,
        )
    });
    stopped.exit_ts = Some(stamp(2));
    stopped.exit_reason = FillReason::StopLoss;
    other.exit_ts = Some(stamp(chain.len() - 1));
    let mut stop = armed(untrusted, time!(09:20), 2, "ce", "stop_loss");
    stop.ts = stamp(1);
    let stored = stored_of(vec![stopped, other], None);
    let stored = StoredView {
        days: vec![view_day(untrusted, Some(0))],
        ..stored
    };
    let rows = read(&root, &stored, &run_of(vec![stop], "next_touch"));
    assert_eq!(rows[0].unknown.as_deref(), Some(AXIS_UNTRUSTED));
    assert_eq!(rows[0].held_to_price, None);
}

#[test]
fn beside_the_attribution_it_opens_a_day_the_attribution_leaves_and_changes_none_of_its_rows() {
    let root = tempfile::tempdir().unwrap();
    write_market(root.path(), [LTP_AT_CLOSE, BID_AT_CLOSE, ASK_AT_CLOSE]);
    let stored = stored_of(trades(Side::Sell), None);
    let run = run_of(
        vec![armed(DAY, time!(10:00), 2, "ce", "stop_loss")],
        "next_touch",
    );
    let sessions = sessions();
    let attribution = Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: &[],
            sessions: &sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes: MinuteBasis::default(),
    });
    assert!(attribution.dates().is_empty());
    let held_on = HeldOn::new(HeldOnGiven {
        trades: &stored.trades,
        days: &stored.days,
        run: &run,
        kind: stored.kind,
        candle_folder: false,
    });
    let mut both = Both::new(attribution, held_on);
    assert_eq!(both.dates(), [DAY]);
    let source = stored.sources(root.path());
    walk(
        source,
        both.dates(),
        &mut both,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    let out = tempfile::tempdir().unwrap();
    both.write(out.path()).unwrap();
    let rows: Vec<AttributionRow> = read_table(&out.path().join(ATTRIBUTION_FILE)).unwrap();
    assert_eq!(rows[0].unknown.as_deref(), Some(NO_RISK_FREE_RATE));
    assert_eq!(rows[0].reads, 0);
    let held: Vec<HeldOnRow> = read_table(&out.path().join(HELD_ON_FILE)).unwrap();
    assert_eq!(held[0].held_to_price, Some(ASK_AT_CLOSE));
}
