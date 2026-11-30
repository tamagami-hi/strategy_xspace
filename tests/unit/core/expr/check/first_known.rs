use crate::expr::support::{DAY_ONE, Tape, bar, compiled, evaluator, once, refused};
use crate::expr::{
    Anchor, Compared, E_EXPR_TYPE, Evaluator, OperandClock, Relation, StraddleRef, Strike, Value,
};

const ATM: StraddleRef = StraddleRef::At(Strike::Atm(0));
const FIBONACCI: [usize; 6] = [5340, 3300, 2040, 1260, 780, 480];
const LADDER_EXIT: &str = r#"straddle("atm") crosses_above 1.02 * first_known(ema(straddle("atm"), 5340), ema(straddle("atm"), 3300), ema(straddle("atm"), 2040), ema(straddle("atm"), 1260), ema(straddle("atm"), 780), ema(straddle("atm"), 480))"#;

fn straddle_at(second: u64, paise: Option<i64>) -> Tape {
    let mut tape = Tape::at(second);
    tape.straddles = paise.map(|paise| (ATM, paise)).into_iter().collect();
    tape
}

fn rising(second: u64) -> i64 {
    10_000 + 200 * (second as i64 - 1)
}

fn ema_of(length: usize) -> String {
    format!(r#"ema(straddle("atm"), {length})"#)
}

fn ladder_of(longest_first: &[usize]) -> String {
    let lines: Vec<String> = longest_first.iter().map(|length| ema_of(*length)).collect();
    format!("first_known({})", lines.join(", "))
}

fn paise(value: &Value) -> Option<i64> {
    value.number().map(|number| number.round() as i64)
}

fn run(text: &str, straddle: &[Option<i64>]) -> Vec<Value> {
    let mut program = evaluator(text);
    (1..)
        .zip(straddle)
        .map(|(second, paise)| program.step(&straddle_at(second, *paise), second))
        .collect()
}

fn only(text: &str) -> Compared {
    let found = compiled(text).comparisons().to_vec();
    assert_eq!(found.len(), 1, "{text}");
    found[0].clone()
}

fn refused_as_type(text: &str, offset: usize) {
    let errors = refused(text);
    assert_eq!(errors.len(), 1, "{text}: {errors:?}");
    assert_eq!(errors[0].code, E_EXPR_TYPE, "{text}: {errors:?}");
    assert_eq!(errors[0].offset, offset, "{text}: {errors:?}");
}

#[test]
fn the_ladder_trails_the_longest_known_line_and_steps_to_each_as_it_appears() {
    let straddle: Vec<Option<i64>> = (1..=9).map(|second| Some(rising(second))).collect();
    let seen: Vec<Option<i64>> = run(&ladder_of(&[8, 5, 3]), &straddle)
        .iter()
        .map(paise)
        .collect();
    let three = [None, None, Some(10_200), Some(10_400)];
    let five = [Some(10_400), Some(10_600), Some(10_800)];
    let eight = [Some(10_700), Some(10_900)];
    assert_eq!(seen, [&three[..], &five[..], &eight[..]].concat());
}

#[test]
fn the_fibonacci_ladder_equals_each_lone_line_from_the_second_it_is_known() {
    let mut ladder = evaluator(&ladder_of(&FIBONACCI));
    let mut lines: Vec<(usize, Evaluator)> = FIBONACCI
        .iter()
        .map(|length| (*length, evaluator(&ema_of(*length))))
        .collect();
    for sample in 1..=5_400_usize {
        let second = DAY_ONE + sample as u64;
        let tape = straddle_at(second, Some(20_000 + (sample as i64 * 37) % 1_000));
        let seen = ladder.step(&tape, second);
        let alone: Vec<(usize, Value)> = lines
            .iter_mut()
            .map(|(length, line)| (*length, line.step(&tape, second)))
            .collect();
        let longest = alone.iter().find(|(length, _)| *length <= sample);
        let expected = longest.map_or(Value::Unknown, |(_, value)| value.clone());
        assert_eq!(expected.is_known(), sample >= 480, "sample {sample}");
        assert_eq!(seen, expected, "sample {sample}");
    }
}

#[test]
fn a_step_down_to_a_longer_line_can_fire_a_crossing_while_the_straddle_stands_still() {
    let straddle = [10_000, 10_000, 13_000, 11_900, 11_900].map(Some);
    let crossing = |line: &str| format!(r#"straddle("atm") crosses_above {line}"#);
    let ladder = run(&crossing(&ladder_of(&[5, 2])), &straddle);
    let short = run(&crossing(&ema_of(2)), &straddle);
    assert_eq!(ladder[3..], [Value::Bool(false), Value::Bool(true)]);
    assert_eq!(short[3..], [Value::Bool(false), Value::Bool(false)]);
}

#[test]
fn a_longer_line_reset_by_an_unknown_sample_falls_back_to_the_shorter_and_returns() {
    let mut ladder = evaluator(r#"first_known(ema(spot, 4), ema(straddle("atm"), 2))"#);
    let spot = [1, 1, 1, 1, 0, 1, 1, 1, 1].map(|known| (known == 1).then_some(50_000));
    let seen: Vec<Option<i64>> = (1..)
        .zip(spot)
        .map(|(second, spot)| {
            let tape = straddle_at(second, Some(10_000));
            let tape = spot.map_or(tape.clone(), |paise| tape.with_spot(paise));
            paise(&ladder.step(&tape, second))
        })
        .collect();
    let (long, short) = (Some(50_000), Some(10_000));
    let expected = [None, short, short, long, short, short, short, short, long];
    assert_eq!(seen, expected);
}

#[test]
fn a_gap_in_the_straddle_resets_every_line_and_they_return_shortest_first() {
    let straddle: Vec<Option<i64>> = (1..=14)
        .map(|second| (second != 7).then(|| rising(second)))
        .collect();
    let seen: Vec<Option<i64>> = run(&ladder_of(&[5, 3]), &straddle)
        .iter()
        .map(paise)
        .collect();
    let lag = |second: u64, behind: i64| Some(rising(second) - behind);
    let mut expected = vec![
        None,
        None,
        lag(3, 200),
        lag(4, 200),
        lag(5, 400),
        lag(6, 400),
    ];
    expected.extend([None, None, None, lag(10, 200), lag(11, 200)]);
    expected.extend([lag(12, 400), lag(13, 400), lag(14, 400)]);
    assert_eq!(seen, expected);
}

#[test]
fn it_takes_two_to_eight_prices_or_two_to_eight_numbers() {
    refused_as_type("first_known(spot)", 0);
    refused_as_type("first_known()", 0);
    refused_as_type(&format!("first_known({})", ["spot"; 9].join(", ")), 0);
    refused_as_type("first_known(spot, ema(spot, 3))", 18);
    refused_as_type("first_known(ema(spot, 3), spot)", 26);
    refused_as_type("first_known(spot, 24987.355)", 18);
    refused_as_type("first_known(time, 10:00:00)", 12);
    refused_as_type("first_known(spot > 1, spot > 2)", 12);
    let eight = format!("first_known({}) > 1", ["spot"; 8].join(", "));
    assert!(refused(&eight).is_empty());
    assert!(refused("first_known(spot, spot[1]) > 1").is_empty());
    assert!(refused("first_known(ema(spot, 3), 100) > 1").is_empty());
}

#[test]
fn its_clock_is_the_join_of_its_arguments_clocks() {
    let clock = |text: &str| only(&format!("{text} > 1")).left.clock;
    let close = r#"bar(spot, "5m").close"#;
    let bars = format!(r#"first_known({close}, bar(spot, "5m").open)"#);
    assert_eq!(clock(&bars), OperandClock::Bars(0));
    assert_eq!(clock("first_known(dte, 7)"), OperandClock::Scalar);
    assert_eq!(clock("first_known(5, 7)"), OperandClock::Constant);
    assert_eq!(clock("first_known(dte, vix)"), OperandClock::Second);
    let scalar_and_bars = r#"first_known(dte, bar(spot, "5m").volume)"#;
    assert_eq!(clock(scalar_and_bars), OperandClock::Bars(0));
    let with_seconds = format!("first_known({close}, spot)");
    assert_eq!(clock(&with_seconds), OperandClock::Second);
    let two_feeds = format!(r#"first_known({close}, bar(spot, "15m").close)"#);
    assert_eq!(clock(&two_feeds), OperandClock::Second);
    assert_eq!(
        clock("first_known(ema(spot, 3), 100)"),
        OperandClock::Second
    );
}

#[test]
fn a_number_literal_beside_a_price_is_rupees_as_in_a_sum() {
    assert!(refused("first_known(spot, 24987.35)").is_empty());
    let unknown = Tape::at(1);
    let known = Tape::at(1).with_spot(2_500_000);
    let fallback = "first_known(spot, 24987.35)";
    assert_eq!(once(fallback, &unknown), Value::Price(2_498_735));
    assert_eq!(once(fallback, &known), Value::Price(2_500_000));
    assert_eq!(
        once("first_known(24987.35, spot)", &known),
        Value::Price(2_498_735)
    );
    let level = r#"first_known(spot, param("level"))"#;
    assert_eq!(once(level, &unknown), Value::Price(2_498_735));
    assert_eq!(
        once("first_known(spot, 24900 + 50)", &unknown),
        Value::Price(2_495_000)
    );
    assert_eq!(
        once("first_known(ema(spot, 3), 100)", &unknown),
        Value::Number(100.0)
    );
    refused_as_type(r#"first_known(spot, param("pct"))"#, 18);
}

#[test]
fn on_bars_the_warm_up_is_the_longest_arguments_and_that_line_is_known_after_it() {
    let close = r#"bar(spot, "5m").close"#;
    let ladder = format!("first_known(ema({close}, 20), ema({close}, 3))");
    assert_eq!(compiled(&ladder).bar_feeds()[0].samples, 20);
    assert_eq!(compiled(&format!("{ladder}[2]")).bar_feeds()[0].samples, 22);
    let warmed = |count: u64| {
        let mut run = evaluator(&ladder);
        let bars: Vec<_> = (1..=count).map(|n| bar(n * 300, n as i64)).collect();
        run.warm_up(0, &bars);
        run.start_day();
        run.step(&Tape::at(DAY_ONE), DAY_ONE)
    };
    assert_eq!(warmed(20), Value::Number(10.5));
    assert_eq!(warmed(19), Value::Number(18.0));
}

#[test]
fn a_crossing_on_a_bar_clock_ladder_pairs_each_bar_with_the_previous_bars_choice() {
    let close = r#"bar(spot, "5m").close"#;
    let bars = vec![bar(300, 500), bar(600, 900), bar(900, 1_000)];
    let seen = |text: &str| -> Vec<Value> {
        let mut run = evaluator(text);
        let at = |second| Tape::at(second).with_feed(bars.clone());
        [300, 301, 600, 601, 900]
            .iter()
            .map(|second| run.step(&at(*second), *second))
            .collect()
    };
    let (no, yes) = (Value::Bool(false), Value::Bool(true));
    let ladder = seen(&format!("first_known({close}[1], {close}) crosses_above 7"));
    let expected = [
        Value::Unknown,
        no.clone(),
        no.clone(),
        no.clone(),
        yes.clone(),
    ];
    assert_eq!(ladder, expected);
    let plain = seen(&format!("{close} crosses_above 7"));
    assert_eq!(plain, [Value::Unknown, no.clone(), yes, no.clone(), no]);
}

#[test]
fn a_bar_argument_is_known_only_once_its_bar_has_closed() {
    let bars = vec![bar(300, 500)];
    let mut ladder = evaluator(r#"first_known(bar(spot, "5m").close, spot)"#);
    let at = |second, paise| Tape::at(second).with_spot(paise).with_feed(bars.clone());
    assert_eq!(ladder.step(&at(299, 400), 299), Value::Price(400));
    assert_eq!(ladder.step(&at(300, 501), 300), Value::Price(500));
    assert_eq!(ladder.step(&at(301, 502), 301), Value::Price(500));
}

#[test]
fn on_one_bar_feed_it_is_sampled_only_when_a_bar_closes() {
    let program = compiled(r#"first_known(bar(spot, "5m").close[1], bar(spot, "5m").close) > 1"#);
    let slot = program.comparisons()[0].left.slot;
    let mut ladder = program.evaluator();
    let bars = vec![bar(300, 500), bar(600, 900)];
    let at = |second| Tape::at(second).with_feed(bars.clone());
    ladder.step(&at(300), 300);
    assert!(ladder.sampled(slot));
    assert_eq!(ladder.value(slot), &Value::Price(500));
    ladder.step(&at(301), 301);
    assert!(!ladder.sampled(slot));
    ladder.step(&at(600), 600);
    assert!(ladder.sampled(slot));
    assert_eq!(ladder.value(slot), &Value::Price(500));
}

#[test]
fn the_ladder_exit_is_one_trailing_line_on_the_atm_straddle() {
    let part = only(LADDER_EXIT);
    assert_eq!(part.relation, Relation::CrossesAbove);
    assert_eq!(part.right.anchor, Some(Anchor::AtmStraddle));
    assert!(!part.right.is_anchor_read);
    assert!(part.right.text.starts_with("1.02 * first_known(ema("));
    assert_eq!(part.right.clock, OperandClock::Second);
    assert_eq!(part.left.anchor, Some(Anchor::AtmStraddle));
    assert!(part.left.is_anchor_read);
    assert_eq!(part.anchor(), Some(&Anchor::AtmStraddle));
    assert!(part.is_drawn());
}

#[test]
fn it_keeps_an_anchor_only_when_its_arguments_share_it() {
    let anchor = |text: &str| only(&format!("{text} > 1")).left.anchor;
    let atm = Some(Anchor::AtmStraddle);
    let shared = r#"first_known(ema(straddle("atm"), 5), sma(straddle("atm"), 3))"#;
    assert_eq!(anchor(shared), atm);
    assert_eq!(anchor(r#"first_known(ema(straddle("atm"), 5), 100)"#), atm);
    assert_eq!(
        anchor("first_known(spot, ago(spot, 5m))"),
        Some(Anchor::Spot)
    );
    let two = r#"first_known(ema(spot, 5), ema(straddle("atm"), 3))"#;
    assert_eq!(anchor(two), None);
    let dropped = r#"first_known(rsi(straddle("atm"), 5), ema(straddle("atm"), 3))"#;
    assert_eq!(anchor(dropped), None);
}

#[test]
fn parameters_set_its_lengths_and_the_factor_as_they_do_elsewhere() {
    let line = r#"first_known(ema(straddle("atm"), param("fast")), ema(straddle("atm"), 2))"#;
    let exit = format!(r#"straddle("atm") crosses_above param("fine") * {line}"#);
    assert_eq!(only(&exit).right.anchor, Some(Anchor::AtmStraddle));
    let straddle: Vec<Option<i64>> = (1..=3).map(|second| Some(rising(second))).collect();
    let seen: Vec<Option<i64>> = run(line, &straddle).iter().map(paise).collect();
    assert_eq!(seen, [None, Some(10_100), Some(10_200)]);
}
