use super::RunMarket;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{Cell, cell_frame, fixtures, ltp_day, ltp_frame, named};
use crate::backtest::support::example;
use crate::clock::unix_second;
use crate::costs::charges::Tables;
use crate::exchange::Exchange;
use crate::expr::{DataMode, Env, Market, MinuteSeries, Underlying, Value, compile};
use crate::greeks::frame_pricing;
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE, reference, six_day_cases, unquoted_then_priced};
use crate::registry::minutes::{MinuteRow, Pricing, minute_rows};
use crate::registry::table::Registry;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use crate::view::View;
use crate::view::atm::atm_of;
use crate::view::straddle::{cheapest_straddle, straddle_at};
use crate::view::straddle_vwap::{StraddleOf, straddle_vwap_line};
use std::collections::BTreeMap;
use std::sync::Arc;
use time::macros::{date, time};

const SECOND_MS: u64 = 1_000;
const TRACKED: [StraddleOf; 2] = [StraddleOf::Atm, StraddleOf::Strike(2_500_000)];

fn sessions() -> Vec<SessionRow> {
    vec![SessionRow {
        id: 11,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
        on_date: None,
    }]
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }]
}

pub(super) fn walk<T>(
    day: &Arc<DayColumns>,
    minute_rows: &[MinuteRow],
    seconds: &[u64],
    read: impl FnMut(&dyn Market, u64) -> T,
) -> Vec<T> {
    let tracked = |view: &mut View<'_>| {
        for of in TRACKED {
            view.track_straddle_vwap(of);
        }
        Vec::new()
    };
    walk_with(day, minute_rows, seconds, tracked, read)
}

pub(super) fn walk_with<T>(
    day: &Arc<DayColumns>,
    minute_rows: &[MinuteRow],
    seconds: &[u64],
    tracked: impl FnOnce(&mut View<'_>) -> Vec<Option<usize>>,
    mut read: impl FnMut(&dyn Market, u64) -> T,
) -> Vec<T> {
    let document = example();
    let registry = Registry::default();
    let (rates, sessions) = (rates(), sessions());
    let rules = DayRules {
        document: &document,
        date: day.date(),
        dte: None,
        session_dte: None,
        nearest: None,
        lot: None,
        lot_sizes: &[],
        risk_free_rates: &rates,
        prior_range: None,
        sessions: &sessions,
        holidays: &[],
        exchange: crate::exchange::Exchange::Nse,
        session_end: 0,
        session_close: time!(15:30),
        registry: &registry,
        in_run: None,
        special_session: false,
        session_open: 0,
        expressions: None,
        market_rows: &[],
        minute_rows,
        entries_end: None,
    };
    let strategy = Strategy::new(rules);
    let context = Context {
        date: day.date(),
        exchange: Exchange::Nse,
        close_second: 0,
        tables: Tables {
            charges: &[],
            plan: None,
        },
        model: Model::NEXT_TOUCH,
    };
    let sim = Sim::new(context, "NIFTY", 1, 1);
    let mut view = View::new(Arc::clone(day), &registry);
    let tracks = tracked(&mut view);
    let previous = BTreeMap::new();
    seconds
        .iter()
        .map(|second| {
            view.advance(*second);
            let market = RunMarket {
                strategy: &strategy,
                view: &view,
                sim: &sim,
                now: Moment {
                    second: *second,
                    realised: None,
                    vix: None,
                    vix_open: None,
                    vix_second: None,
                },
                tracks: &tracks,
                previous: &previous,
                named_vix: &[],
            };
            read(&market, *second)
        })
        .collect()
}

pub(super) fn read_at(day: &Arc<DayColumns>, text: &str, seconds: &[u64]) -> Vec<Value> {
    let env = Env {
        parameters: Vec::new(),
        data_mode: Some(DataMode::PerSecond),
        candle_seconds: 60,
        underlying: Underlying::Index,
        leg_ids: Vec::new(),
    };
    let mut evaluator = compile(text, &env).unwrap().evaluator();
    walk(day, &[], seconds, |market, second| {
        evaluator.step(market, second)
    })
}

fn every_second(day: &DayColumns) -> Vec<u64> {
    (0..day.len()).map(|frame| day.second(frame)).collect()
}

fn replay_atm_iv(day: &Arc<DayColumns>) -> Vec<Value> {
    let registry = Registry::default();
    let mut view = View::new(Arc::clone(day), &registry);
    view.advance(day.second(day.len() - 1));
    let (rates, sessions) = (rates(), sessions());
    view.captured()
        .map(|snapshot| {
            let iv = frame_pricing(&snapshot, &rates, &sessions)
                .ok()
                .and_then(|pricing| pricing.atm_iv(&snapshot));
            iv.map_or(Value::Unknown, Value::Number)
        })
        .collect()
}

#[test]
fn atm_iv_in_an_expression_is_the_replay_s_atm_iv_line_at_every_second() {
    let all = reference();
    let cases = six_day_cases(&all);
    let root = unquoted_then_priced(&cases, SIX_DAYS_MS);
    let day = DayColumns::open(
        root.path(),
        named("NIFTY"),
        date!(2026 - 10 - 28),
        &WIRE_ORDER,
    );
    let day = Arc::new(day.unwrap());
    let found = read_at(&day, "atm_iv", &every_second(&day));
    assert_eq!(found, replay_atm_iv(&day));
    assert_eq!(found[0], Value::Unknown);
    let known = found[1].number().unwrap();
    assert!((known - TWELVE).abs() < 5e-4, "{known}");
    let after = day.second(2) + 60;
    let minute = walk(&day, &[], &[after], |market, _| {
        market.minute(MinuteSeries::AtmIv, 385)
    });
    assert_eq!(minute, [found[2].number()]);
}

#[test]
fn straddles_follow_each_frame_s_own_axis_and_read_nothing_after_t() {
    let first = [(2_490_000, 10_000, 9_000), (2_500_000, 9_000, 9_500)];
    let later = [
        (2_500_000, 9_100, 9_400),
        (2_510_000, 8_000, 9_000),
        (2_520_000, 7_000, 0),
    ];
    let start = SIX_DAYS_MS - 3_600 * SECOND_MS;
    let (_root, day) = ltp_day(&[
        ltp_frame(start, 2_496_000, &first),
        ltp_frame(start + 5 * SECOND_MS, 2_512_000, &later),
    ]);
    let atm = |frame: usize| {
        let strikes = day.strikes(frame);
        let position = atm_of(strikes, day.spot(frame).unwrap()).unwrap();
        straddle_at(&day, frame, position)
    };
    let price = |paise: Option<i64>| paise.map_or(Value::Unknown, Value::Price);
    let at = start / SECOND_MS;
    let seconds = [at - 1, at, at + 3, at + 5];
    let atm_read = read_at(&day, r#"straddle("atm")"#, &seconds);
    let at_frame = [None, atm(0), atm(0), atm(1)];
    assert_eq!(atm_read, at_frame.map(price));
    assert_eq!(atm_read[1], Value::Price(18_500));
    assert_eq!(atm_read[3], Value::Price(17_000));
    let cheapest = |frame| cheapest_straddle(&day, frame).map(|(_, premium)| premium);
    let min_read = read_at(&day, r#"straddle("min")"#, &seconds);
    assert_eq!(
        min_read,
        [None, cheapest(0), cheapest(0), cheapest(1)].map(price)
    );
    let above = read_at(&day, r#"straddle("atm+1")"#, &seconds);
    assert_eq!(above, [None, None, None, None].map(price));
    let exact = read_at(&day, r#"straddle("strike:25000")"#, &seconds);
    assert_eq!(exact[2], Value::Price(18_500));
    assert_eq!(exact[3], Value::Price(18_500));
}

const SERIES: [MinuteSeries; 4] = [
    MinuteSeries::Spot,
    MinuteSeries::AtmStraddle,
    MinuteSeries::MinStraddle,
    MinuteSeries::AtmIv,
];

#[test]
fn a_run_reads_today_s_minutes_as_the_table_writes_them_and_only_once_completed() {
    let date = date!(2026 - 10 - 28);
    let at = |hour: u8, minute: u8, second: u8| {
        unix_second(date, time::Time::from_hms(hour, minute, second).unwrap())
    };
    let wide = [(2_490_000, 10_000, 9_000), (2_500_000, 9_000, 9_500)];
    let narrow = [(2_500_000, 9_300, 9_800), (2_510_000, 8_000, 9_000)];
    let (_root, day) = ltp_day(&[
        ltp_frame(at(9, 15, 10) * SECOND_MS, 2_496_000, &wide),
        ltp_frame(at(9, 15, 59) * SECOND_MS, 2_503_000, &narrow),
        ltp_frame(at(9, 17, 5) * SECOND_MS, 2_512_000, &narrow),
    ]);
    let (rates, sessions) = (rates(), sessions());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let table = minute_rows(&day, pricing);
    let seconds = [at(9, 15, 59), at(9, 16, 0), at(9, 17, 59), at(9, 18, 0)];
    let read = walk(&day, &[], &seconds, |market, _| {
        let minutes = [0, 2].map(|minute| SERIES.map(|series| market.minute(series, minute)));
        (minutes, market.session_minutes())
    });
    let row = |minute: usize| SERIES.map(|series| table[minute].value(series));
    let none = [None; 4];
    let found: Vec<_> = read.iter().map(|(minutes, _)| *minutes).collect();
    assert_eq!(
        found,
        [
            [none, none],
            [row(0), none],
            [row(0), none],
            [row(0), row(2)]
        ]
    );
    assert_eq!(row(0)[0], Some(2_503_000.0));
    assert!(read.iter().all(|(_, minutes)| *minutes == Some(375)));
}

#[test]
fn a_run_reads_earlier_sessions_over_the_minutes_they_share_strictly_before_its_day() {
    let blank = |date, minute: u16, spot| MinuteRow {
        date,
        minute,
        spot,
        atm_straddle: None,
        min_straddle: None,
        atm_iv: None,
    };
    let day_of = |date, minutes: u16| -> Vec<MinuteRow> {
        let spot = |minute: u16| Some(100 + i64::from(minute));
        (0..minutes)
            .map(|minute| blank(date, minute, spot(minute)))
            .collect()
    };
    let (complete, short, today) = (
        date!(2026 - 10 - 26),
        date!(2026 - 10 - 27),
        date!(2026 - 10 - 28),
    );
    let rows = [
        day_of(complete, 375),
        day_of(short, 374),
        day_of(today, 375),
    ]
    .concat();
    let (_root, day) = ltp_day(&[ltp_frame(SIX_DAYS_MS, 2_500_000, &[(2_500_000, 1, 1)])]);
    let read = walk(&day, &rows, &[SIX_DAYS_MS / SECOND_MS], |market, _| {
        let spot = MinuteSeries::Spot;
        (
            market.earlier_minutes(spot, 1),
            market.earlier_minutes(spot, 2),
            market.earlier_minutes(spot, 3),
        )
    });
    let values = |minutes: u16| -> Vec<Option<f64>> {
        (0..minutes)
            .map(|minute| Some(100.0 + f64::from(minute)))
            .collect()
    };
    let (full, shorter) = (values(375), values(374));
    assert_eq!(
        read,
        [(Some(vec![shorter.clone()]), Some(vec![full, shorter]), None)]
    );
}

#[test]
fn straddle_vwap_in_an_expression_is_the_replay_s_line_at_every_second() {
    let root = fixtures().join("examples/sides");
    let day = DayColumns::open(&root, named("NIFTY"), date!(2026 - 11 - 04), &WIRE_ORDER);
    let day = Arc::new(day.unwrap());
    let seconds = every_second(&day);
    let texts = [
        r#"straddle_vwap("atm")"#,
        r#"straddle_vwap("strike:25000")"#,
    ];
    for (text, of) in texts.into_iter().zip(TRACKED) {
        let line = straddle_vwap_line(&day, of);
        let wanted: Vec<Value> = line
            .into_iter()
            .map(|vwap| vwap.map_or(Value::Unknown, Value::Number))
            .collect();
        assert_eq!(read_at(&day, text, &seconds), wanted, "{text}");
    }
    let read = read_at(&day, r#"straddle_vwap("atm")"#, &seconds);
    assert_eq!(read[..2], [Value::Unknown, Value::Unknown]);
    assert_eq!(read[9], Value::Number(20_411.0));
    let between = [seconds[8] + 58, seconds[8] + 59];
    let minute = read_at(&day, r#"straddle_vwap("atm")"#, &between);
    assert_eq!(
        minute,
        [Value::Number(119_650.0 / 6.0), Value::Number(20_411.0)]
    );
}

#[test]
fn an_option_s_ltp_is_unknown_to_an_expression_until_the_contract_trades_that_day() {
    let quoted = |ltp, volume| Cell {
        ltp,
        oi: 1_000,
        volume,
        bid: ltp - 10,
        ask: ltp + 10,
    };
    let start = SIX_DAYS_MS - 3_600 * SECOND_MS;
    let frame = |at: u64, call| cell_frame(at, 2_500_000, &[(2_500_000, call, quoted(9_000, 30))]);
    let (_root, day) = ltp_day(&[
        frame(start, quoted(5_000, 0)),
        frame(start + SECOND_MS, quoted(10_000, 12)),
    ]);
    let at = start / SECOND_MS;
    let read = |text| read_at(&day, text, &[at, at + 1]);
    assert_eq!(
        read(r#"option("atm", "CE").ltp"#),
        [Value::Unknown, Value::Price(10_000)]
    );
    assert_eq!(
        read(r#"option("strike:25000", "CE").ltp"#),
        [Value::Unknown, Value::Price(10_000)]
    );
    assert_eq!(
        read(r#"option("atm", "CE").bid"#),
        [Value::Price(4_990), Value::Price(9_990)]
    );
    assert_eq!(
        read(r#"option("atm", "PE").ltp"#),
        [Value::Price(9_000), Value::Price(9_000)]
    );
}
