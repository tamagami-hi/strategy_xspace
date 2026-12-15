use super::*;
use crate::archive::layout::Underlying;
use crate::backtest::support::{Bench, example, fields};
use crate::clock::unix_second;
use crate::costs::support::plans;
use crate::metrics::intraday::{FillCost, intraday_max_drawdown};
use crate::metrics::value::Value;
use crate::results::view::ViewDay;
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::series::column_of;
use crate::spec::series::columns;
use time::macros::{date, time};
use time::{Date, Time};

const DAY: Date = date!(2026 - 10 - 26);

struct Fixture {
    bench: Bench,
    document: Document,
    day: Arc<DayColumns>,
}

fn fixture() -> Fixture {
    let bench = Bench::examples();
    let given = example();
    let document = resolve(&given, &defaults(&given.parameters)).unwrap();
    let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = Arc::new(DayColumns::open(&bench.archive, nifty, DAY, &wanted).unwrap());
    Fixture {
        bench,
        document,
        day,
    }
}

impl Fixture {
    fn open(&self) -> DayRun<'_> {
        let setup = DaySetup {
            document: &self.document,
            registry: &self.bench.registry,
            tables: AdminRows {
                sessions: &self.bench.sessions,
                lot_sizes: &self.bench.lot_sizes,
                charges: &self.bench.charges,
                holidays: &[],
                ticks: &[],
            },
            brokerage: Some(Plan {
                name: "flat 20",
                rows: plans(),
                freezes: crate::costs::freeze::Freezes::NONE,
            }),
            model: Model::NEXT_TOUCH,
            in_run: None,
            risk_free_rates: &[],
            prior_range: None,
            expressions: None,
            market_rows: &[],
            minute_rows: &[],
            entries_end: None,
            pricing: None,
            ticks: None,
        };
        let vix = VixDay::of(Some(Arc::clone(&self.day)));
        DayRun::open(&setup, Arc::clone(&self.day), vix, Start::DAY).unwrap()
    }
}

fn at(clock: Time) -> u64 {
    unix_second(DAY, clock)
}

fn go() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn stepping_a_day_in_pieces_gives_what_one_pass_and_the_run_give() {
    let fixture = fixture();
    let whole = fixture.open().finish(&go()).unwrap();
    let mut pieces = fixture.open();
    for clock in [
        time!(09:20:00),
        time!(09:20:01),
        time!(11:42:17),
        time!(11:42:17),
        time!(13:05:44),
        time!(15:15:00),
    ] {
        pieces.step_to(at(clock), &go()).unwrap();
    }
    assert_eq!(pieces.finish(&go()).unwrap(), whole);
    let simulated = fixture
        .bench
        .simulate(&fixture.document, fields(DAY, DAY), None);
    assert_eq!(simulated.fills, whole.fills);
    assert_eq!(simulated.trades, whole.trades);
    assert_eq!(simulated.events, whole.events);
    assert_eq!(simulated.equity, whole.equity);
    assert_eq!(simulated.days, [whole.row]);
}

#[test]
fn the_intraday_drawdown_is_the_one_a_walk_of_every_real_second_finds() {
    let fixture = fixture();
    let mut day = fixture.open();
    let (mut peak, mut deepest, mut seconds) = (0i64, 0i64, 0u64);
    for second in at(time!(09:15:00))..at(time!(15:30:00)) {
        day.step_to(second, &go()).unwrap();
        let state = day.state();
        if state.second != Some(second) {
            continue;
        }
        let (Some(realised), Some(unrealised), Some(charges)) =
            (state.realised, state.unrealised, state.charges)
        else {
            continue;
        };
        let equity = realised + unrealised - charges;
        peak = peak.max(equity);
        deepest = deepest.max(peak - equity);
        seconds += 1;
    }
    let done = day.finish(&go()).unwrap();
    let net = done.row.net_pnl.unwrap();
    let through_the_close = deepest.max(peak - net);
    let costs: Vec<FillCost> = done
        .fills
        .iter()
        .map(|fill| FillCost {
            date: fill.date,
            ts: fill.ts,
            nano: fill.charges.total().unwrap(),
        })
        .collect();
    let viewed = ViewDay {
        day: done.row.clone(),
        kept: true,
        removed_by: None,
        pct_slippage: None,
    };
    let found = intraday_max_drawdown(&done.path, &[viewed], &costs);
    let Some(Value::Whole(walked)) = found.value else {
        panic!("{found:?}");
    };
    assert!(through_the_close > 0);
    assert!(
        (walked - through_the_close).abs() <= 2,
        "{walked} against every second's {through_the_close}"
    );
    assert_eq!(found.n, seconds);
}

#[test]
fn the_state_at_a_second_shows_only_what_was_captured_by_then() {
    let fixture = fixture();
    let mut day = fixture.open();
    day.step_to(at(time!(09:20:00)), &go()).unwrap();
    let state = day.state();
    assert_eq!(state.second, Some(at(time!(09:20:00))));
    assert_eq!(state.positions, []);
    assert_eq!(state.realised, Some(0));
    day.step_to(at(time!(09:20:01)), &go()).unwrap();
    let held: Vec<_> = day
        .state()
        .positions
        .iter()
        .map(|held| (held.leg, held.side, held.quantity, held.entry_paise))
        .collect();
    assert_eq!(
        held,
        [(0, Side::Sell, 65, 10_140), (1, Side::Sell, 65, 9_685)]
    );
    let marks: Vec<_> = day
        .state()
        .positions
        .iter()
        .map(|held| (held.ltp_paise, held.pnl_paise))
        .collect();
    assert_eq!(
        marks,
        [(Some(10_150), Some(-650)), (Some(9_690), Some(-325))]
    );
    assert_eq!(day.state().unrealised, Some(-975));
    day.step_to(at(time!(10:00:00)), &go()).unwrap();
    assert_eq!(day.state().second, Some(at(time!(09:45:01))));
}

#[test]
fn a_rerun_from_the_start_to_a_second_gives_the_state_stepping_there_gave() {
    let fixture = fixture();
    let mut stepped = fixture.open();
    for clock in [time!(09:20:01), time!(11:42:18), time!(13:05:45)] {
        stepped.step_to(at(clock), &go()).unwrap();
    }
    let mut seeked = fixture.open();
    seeked.step_to(at(time!(13:05:45)), &go()).unwrap();
    let state = seeked.state();
    assert_eq!(stepped.state(), state);
    assert_eq!(state.second, Some(at(time!(13:05:45))));
    let held: Vec<_> = state
        .positions
        .iter()
        .map(|held| (held.leg, held.entry_paise, held.ltp_paise, held.pnl_paise))
        .collect();
    assert_eq!(
        held,
        [
            (0, 10_125, Some(10_130), Some(-325)),
            (1, 9_685, Some(9_420), Some(17_225))
        ]
    );
    assert_eq!(
        (state.realised, state.unrealised, state.slippage),
        (Some(-167_050), Some(16_900), Some(6_500))
    );
    assert!(state.charges.is_some_and(|charges| charges > 0));
}

#[test]
fn each_fill_and_event_is_taken_once() {
    let fixture = fixture();
    let whole = fixture.open().finish(&go()).unwrap();
    let mut day = fixture.open();
    let (mut fills, mut events) = (Vec::new(), Vec::new());
    for clock in [
        time!(09:20:01),
        time!(09:20:01),
        time!(11:42:18),
        time!(15:15:01),
    ] {
        day.step_to(at(clock), &go()).unwrap();
        let new = day.take_new();
        fills.extend(new.fills);
        events.extend(new.events);
    }
    assert_eq!(fills, whole.fills);
    let key = |event: &Event| (event.ts, event.kind.clone(), event.leg);
    events.sort_by_key(key);
    let mut all = whole.events.clone();
    all.sort_by_key(key);
    assert_eq!(events, all);
    assert!(day.take_new().fills.is_empty());
}

#[test]
fn the_trades_so_far_are_those_closed_then_each_open_position_with_no_exit() {
    let fixture = fixture();
    let whole = fixture.open().finish(&go()).unwrap();
    let mut day = fixture.open();
    day.step_to(at(time!(09:20:00)), &go()).unwrap();
    assert_eq!(day.trades_so_far(), []);
    day.step_to(at(time!(13:05:45)), &go()).unwrap();
    let so_far = day.trades_so_far();
    let closed = day.closed().len();
    assert!(closed > 0);
    assert_eq!(&so_far[..closed], day.closed());
    let mut open: Vec<_> = so_far[closed..]
        .iter()
        .map(|trade| {
            (
                trade.leg,
                trade.entry_price,
                trade.exit_ts,
                trade.exit_price,
            )
        })
        .collect();
    open.sort_unstable();
    assert_eq!(open, [(0, 10_125, None, None), (1, 9_685, None, None)]);
    for trade in &so_far[closed..] {
        let ended = whole
            .trades
            .iter()
            .find(|ended| ended.entry_fill_id == trade.entry_fill_id);
        let ended = ended.unwrap();
        let named = |trade: &Trade| {
            let contract = (trade.option_type, trade.strike, trade.expiry);
            (
                trade.security_id,
                trade.underlying.clone(),
                contract,
                trade.entry_ts,
            )
        };
        assert_eq!(named(trade), named(ended));
    }
}

#[test]
fn the_state_says_brokerage_is_a_floor_once_a_fill_is_charged_with_no_freeze_in_force() {
    let fixture = fixture();
    let mut day = fixture.open();
    day.step_to(at(time!(09:20:00)), &go()).unwrap();
    assert!(!day.state().brokerage_floor);
    day.step_to(at(time!(09:20:01)), &go()).unwrap();
    assert!(day.state().brokerage_floor);
}
