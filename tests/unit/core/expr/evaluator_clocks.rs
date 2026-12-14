use crate::expr::support::{DAY_ONE, Tape, bar, compiled, evaluator, once};
use crate::expr::{FutureSlot, LegField, PriceField, QuantityField, Source, Value};

const BOTH_KNOWN: Value = Value::Bool(true);

fn spot_at(second: u64, paise: i64) -> Tape {
    Tape::at(second).with_spot(paise)
}

fn unknown_at(second: u64) -> Tape {
    Tape::at(second)
}

#[test]
fn a_bar_is_unknown_until_it_has_closed_and_then_holds_as_a_level() {
    let bars = vec![bar(300, 500), bar(600, 900)];
    let mut run = evaluator(r#"bar(spot,"5m").close > 7"#);
    let at = |second| Tape::at(second).with_feed(bars.clone());
    assert_eq!(run.step(&at(299), 299), Value::Unknown);
    assert_eq!(run.step(&at(300), 300), Value::Bool(false));
    assert_eq!(run.step(&at(599), 599), Value::Bool(false));
    assert_eq!(run.step(&at(600), 600), BOTH_KNOWN);
    assert_eq!(run.step(&at(601), 601), BOTH_KNOWN);
}

#[test]
fn a_series_of_bars_reads_every_field_of_its_last_closed_bar() {
    let mut full = bar(300, 40);
    full.open = 10;
    full.high = 50;
    full.low = 5;
    full.volume = Some(7);
    let tape = Tape::at(300).with_feed(vec![full]);
    let text = |field: &str| format!(r#"bar(spot,"5m").{field}"#);
    assert_eq!(once(&text("open"), &tape), Value::Price(10));
    assert_eq!(once(&text("high"), &tape), Value::Price(50));
    assert_eq!(once(&text("low"), &tape), Value::Price(5));
    assert_eq!(once(&text("close"), &tape), Value::Price(40));
    assert_eq!(once(&text("volume"), &tape), Value::Number(7.0));
    let unknown = Tape::at(300).with_feed(vec![bar(300, 40)]);
    assert_eq!(once(&text("volume"), &unknown), Value::Unknown);
}

#[test]
fn a_mixed_expression_uses_each_series_latest_sample() {
    let bars = vec![bar(300, 500)];
    let mut run = evaluator(r#"spot - bar(spot,"5m").close"#);
    let at = |second, paise| spot_at(second, paise).with_feed(bars.clone());
    assert_eq!(run.step(&at(299, 400), 299), Value::Unknown);
    assert_eq!(run.step(&at(300, 501), 300), Value::Price(1));
    assert_eq!(run.step(&at(301, 502), 301), Value::Price(2));
}

#[test]
fn an_index_counts_samples_on_the_series_own_clock() {
    let mut run = evaluator("spot[2]");
    assert_eq!(run.step(&spot_at(1, 10), 1), Value::Unknown);
    assert_eq!(run.step(&spot_at(2, 20), 2), Value::Unknown);
    assert_eq!(run.step(&spot_at(3, 30), 3), Value::Price(10));
    assert_eq!(run.step(&unknown_at(4), 4), Value::Price(20));
    assert_eq!(run.step(&spot_at(5, 50), 5), Value::Price(30));
    assert_eq!(run.step(&spot_at(6, 60), 6), Value::Unknown);
}

#[test]
fn an_index_on_bars_counts_bars_not_seconds() {
    let bars = vec![bar(300, 10), bar(600, 20)];
    let mut run = evaluator(r#"bar(spot,"5m").close[1]"#);
    let at = |second| Tape::at(second).with_feed(bars.clone());
    assert_eq!(run.step(&at(300), 300), Value::Unknown);
    assert_eq!(run.step(&at(599), 599), Value::Unknown);
    assert_eq!(run.step(&at(600), 600), Value::Price(10));
    assert_eq!(run.step(&at(1_000), 1_000), Value::Price(10));
}

#[test]
fn an_index_before_a_field_and_after_it_add_up() {
    let bars = vec![bar(300, 10), bar(600, 20), bar(900, 30)];
    let tape = Tape::at(900).with_feed(bars);
    assert_eq!(once(r#"bar(spot,"5m")[1].close"#, &tape), Value::Price(20));
    assert_eq!(
        once(r#"bar(spot,"5m")[1].close[1]"#, &tape),
        Value::Price(10)
    );
    assert_eq!(once(r#"bar(spot,"5m")[0].close"#, &tape), Value::Price(30));
}

#[test]
fn an_index_on_a_future_or_leg_applies_to_the_field_chosen() {
    let slot = Source::Future(FutureSlot::Current);
    let mut run = evaluator(r#"future("current")[1].oi"#);
    let mut first = Tape::at(1);
    first.quantities.push((slot, QuantityField::Oi, 5));
    let mut second = Tape::at(2);
    second.quantities.push((slot, QuantityField::Oi, 9));
    assert_eq!(run.step(&first, 1), Value::Unknown);
    assert_eq!(run.step(&second, 2), Value::Number(5.0));
    let mut bare = evaluator(r#"future("current")[1]"#);
    let mut priced = Tape::at(1);
    priced.prices.push((slot, PriceField::Ltp, 8));
    bare.step(&priced, 1);
    assert_eq!(bare.step(&priced, 2), Value::Price(8));
    let mut leg = evaluator(r#"leg("l1")[1].pnl"#);
    let mut open = Tape::at(1);
    open.legs.push(("l1".into(), LegField::Pnl, 4));
    leg.step(&open, 1);
    assert_eq!(leg.step(&open, 2), Value::Price(4));
}

#[test]
fn two_bars_closing_in_one_second_are_both_sampled() {
    let bars = vec![bar(300, 10), bar(600, 20)];
    let tape = Tape::at(900).with_feed(bars);
    assert_eq!(once(r#"bar(spot,"5m").close[1]"#, &tape), Value::Price(10));
}

#[test]
fn a_cross_is_true_only_at_the_second_it_happens() {
    let mut run = evaluator("spot crosses_above 1");
    assert_eq!(run.step(&spot_at(1, 90), 1), Value::Unknown);
    assert_eq!(run.step(&spot_at(2, 100), 2), Value::Bool(false));
    assert_eq!(run.step(&spot_at(3, 101), 3), BOTH_KNOWN);
    assert_eq!(run.step(&spot_at(4, 102), 4), Value::Bool(false));
    assert_eq!(run.step(&spot_at(5, 99), 5), Value::Bool(false));
}

#[test]
fn a_cross_below_mirrors_a_cross_above() {
    let mut run = evaluator("spot crosses_below 1");
    assert_eq!(run.step(&spot_at(1, 100), 1), Value::Unknown);
    assert_eq!(run.step(&spot_at(2, 99), 2), BOTH_KNOWN);
    assert_eq!(run.step(&spot_at(3, 98), 3), Value::Bool(false));
    assert_eq!(run.step(&spot_at(4, 100), 4), Value::Bool(false));
}

#[test]
fn touching_the_level_is_not_a_cross_below() {
    let mut run = evaluator("spot crosses_below 1");
    assert_eq!(run.step(&spot_at(1, 101), 1), Value::Unknown);
    assert_eq!(run.step(&spot_at(2, 100), 2), Value::Bool(false));
    assert_eq!(run.step(&spot_at(3, 99), 3), BOTH_KNOWN);
}

#[test]
fn a_cross_compares_the_last_fully_known_pair_across_an_unknown_second() {
    let mut run = evaluator("spot crosses_above 1");
    assert_eq!(run.step(&spot_at(1, 90), 1), Value::Unknown);
    assert_eq!(run.step(&unknown_at(2), 2), Value::Unknown);
    assert_eq!(run.step(&spot_at(3, 110), 3), BOTH_KNOWN);
    assert_eq!(run.step(&spot_at(4, 120), 4), Value::Bool(false));
}

#[test]
fn a_second_series_crossing_a_bar_is_judged_every_second() {
    let bars = vec![bar(300, 500)];
    let mut run = evaluator(r#"spot crosses_above bar(spot,"5m").close"#);
    let at = |second, paise| spot_at(second, paise).with_feed(bars.clone());
    assert_eq!(run.step(&at(300, 490), 300), Value::Unknown);
    assert_eq!(run.step(&at(301, 495), 301), Value::Bool(false));
    assert_eq!(run.step(&at(302, 501), 302), BOTH_KNOWN);
    assert_eq!(run.step(&at(303, 502), 303), Value::Bool(false));
}

#[test]
fn a_new_bar_can_itself_cause_the_cross() {
    let bars = vec![bar(300, 500), bar(600, 450)];
    let mut run = evaluator(r#"spot crosses_above bar(spot,"5m").close"#);
    let at = |second| spot_at(second, 480).with_feed(bars.clone());
    run.step(&at(300), 300);
    assert_eq!(run.step(&at(599), 599), Value::Bool(false));
    assert_eq!(run.step(&at(600), 600), BOTH_KNOWN);
}

#[test]
fn two_bar_series_cross_only_when_a_bar_closes() {
    let close = vec![bar(300, 10), bar(600, 30), bar(900, 40)];
    let mut open = close.clone();
    open[0].open = 20;
    open[1].open = 25;
    open[2].open = 35;
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above bar(spot,"5m").open"#);
    let at = |second| Tape::at(second).with_feed(open.clone());
    assert_eq!(run.step(&at(300), 300), Value::Unknown);
    assert_eq!(run.step(&at(599), 599), Value::Bool(false));
    assert_eq!(run.step(&at(600), 600), BOTH_KNOWN);
    assert_eq!(run.step(&at(601), 601), Value::Bool(false));
    assert_eq!(run.step(&at(900), 900), Value::Bool(false));
}

#[test]
fn a_cross_on_a_bar_clock_stays_silent_between_its_samples() {
    let bars = vec![bar(300, 90), bar(600, 110)];
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above 1"#);
    let at = |second| Tape::at(second).with_feed(bars.clone());
    assert_eq!(run.step(&at(300), 300), Value::Unknown);
    assert_eq!(run.step(&at(301), 301), Value::Bool(false));
    assert_eq!(run.step(&at(600), 600), BOTH_KNOWN);
    assert_eq!(run.step(&at(601), 601), Value::Bool(false));
}

#[test]
fn a_level_holds_where_a_cross_does_not() {
    let bars = vec![bar(300, 110)];
    let mut level = evaluator(r#"bar(spot,"5m").close > 1"#);
    let at = |second| Tape::at(second).with_feed(bars.clone());
    assert_eq!(level.step(&at(300), 300), BOTH_KNOWN);
    assert_eq!(level.step(&at(450), 450), BOTH_KNOWN);
}

#[test]
fn warm_up_bars_stand_before_the_first_second() {
    let program = compiled(r#"bar(spot,"5m").close[2]"#);
    assert_eq!(program.bar_feeds()[0].samples, 3);
    let mut run = program.evaluator();
    run.warm_up(0, &[bar(10, 1), bar(20, 2), bar(30, 3)]);
    run.start_day();
    let today = Tape::at(DAY_ONE).with_feed(vec![bar(DAY_ONE + 300, 4)]);
    assert_eq!(run.step(&today, DAY_ONE), Value::Price(1));
    let later = Tape::at(DAY_ONE + 300).with_feed(vec![bar(DAY_ONE + 300, 4)]);
    assert_eq!(run.step(&later, DAY_ONE + 300), Value::Price(2));
}

#[test]
fn warm_up_gives_a_cross_its_previous_value_at_the_first_new_bar() {
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above 1"#);
    run.warm_up(0, &[bar(10, 90)]);
    run.start_day();
    let bars = vec![bar(DAY_ONE + 300, 110)];
    let opening = Tape::at(DAY_ONE).with_feed(bars.clone());
    assert_eq!(run.step(&opening, DAY_ONE), Value::Bool(false));
    let closed = Tape::at(DAY_ONE + 300).with_feed(bars);
    assert_eq!(run.step(&closed, DAY_ONE + 300), BOTH_KNOWN);
}

#[test]
fn warm_up_reads_no_market_so_a_scalar_in_a_bar_expression_is_unknown_there() {
    let mut run = evaluator(r#"(bar(spot,"5m").close + dte)[1]"#);
    run.warm_up(0, &[bar(10, 1), bar(20, 2)]);
    run.start_day();
    let mut tape = Tape::at(DAY_ONE);
    tape.dte = Some(1);
    tape.feeds = vec![vec![bar(DAY_ONE, 3), bar(DAY_ONE + 1, 4)]];
    assert_eq!(run.step(&tape, DAY_ONE), Value::Unknown);
    tape.second = DAY_ONE + 1;
    assert_eq!(run.step(&tape, DAY_ONE + 1), Value::Number(4.0));
}

#[test]
fn a_later_warm_up_forgets_the_scalars_of_the_last_second() {
    let mut run = evaluator(r#"(bar(spot,"5m").close + dte)[1]"#);
    let mut tape = Tape::at(300).with_feed(vec![bar(300, 1)]);
    tape.dte = Some(1);
    run.step(&tape, 300);
    run.warm_up(0, &[bar(600, 2)]);
    run.start_day();
    let mut next = Tape::at(DAY_ONE).with_feed(vec![bar(DAY_ONE, 3)]);
    next.dte = Some(1);
    assert_eq!(run.step(&next, DAY_ONE), Value::Unknown);
}

#[test]
fn a_new_day_forgets_seconds_and_keeps_bars() {
    let mut run = evaluator(r#"spot[1] + bar(spot,"5m").close[1]"#);
    let at = |second, paise, bars| spot_at(second, paise).with_feed(bars);
    run.step(&at(300, 1, vec![bar(300, 1000)]), 300);
    run.step(&at(600, 2, vec![bar(300, 1000), bar(600, 2000)]), 600);
    assert_eq!(
        run.step(&at(601, 3, vec![bar(300, 1000), bar(600, 2000)]), 601),
        Value::Price(1002)
    );
    run.start_day();
    let next = DAY_ONE;
    let first = at(next, 4, vec![bar(next, 3000)]);
    assert_eq!(run.step(&first, next), Value::Unknown);
    let second = at(next + 1, 5, vec![bar(next, 3000)]);
    assert_eq!(run.step(&second, next + 1), Value::Price(2004));
}

#[test]
fn a_new_day_reads_its_bars_from_the_first() {
    let mut run = evaluator(r#"bar(spot,"5m").close"#);
    run.step(&Tape::at(300).with_feed(vec![bar(300, 1)]), 300);
    run.start_day();
    let today = Tape::at(DAY_ONE).with_feed(vec![bar(DAY_ONE, 2)]);
    assert_eq!(run.step(&today, DAY_ONE), Value::Price(2));
}

#[test]
fn a_constant_expression_is_known_at_once() {
    assert_eq!(once("1 + 2 < 4", &unknown_at(1)), BOTH_KNOWN);
    assert_eq!(once("(1 + 2) * 3", &unknown_at(1)), Value::Number(9.0));
}

#[test]
fn two_evaluators_of_one_program_share_no_state() {
    let program = compiled("spot[1]");
    let mut first = program.evaluator();
    let mut second = program.evaluator();
    first.step(&spot_at(1, 10), 1);
    assert_eq!(first.step(&spot_at(2, 20), 2), Value::Price(10));
    assert_eq!(second.step(&spot_at(2, 20), 2), Value::Unknown);
}

#[test]
fn a_scalar_gives_a_cross_no_new_sample() {
    let bars = vec![bar(300, 90), bar(600, 90)];
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above dte"#);
    let at = |second, dte| {
        let mut tape = Tape::at(second).with_feed(bars.clone());
        tape.dte = Some(dte);
        tape
    };
    assert_eq!(run.step(&at(300, 100), 300), Value::Unknown);
    assert_eq!(run.step(&at(301, 100), 301), Value::Bool(false));
    assert_eq!(run.step(&at(302, 50), 302), Value::Bool(false));
    assert_eq!(run.step(&at(600, 50), 600), BOTH_KNOWN);
}

#[test]
fn two_feeds_mix_on_the_second_with_each_feeds_last_closed_bar() {
    let five = vec![bar(300, 10), bar(600, 20), bar(900, 30)];
    let fifteen = vec![bar(900, 100)];
    let mut run = evaluator(r#"bar(spot,"15m").close - bar(spot,"5m").close"#);
    let at = |second| {
        Tape::at(second)
            .with_feed(fifteen.clone())
            .with_feed(five.clone())
    };
    assert_eq!(run.step(&at(600), 600), Value::Unknown);
    assert_eq!(run.step(&at(900), 900), Value::Price(70));
    assert_eq!(run.step(&at(901), 901), Value::Price(70));
}

#[test]
fn an_index_on_a_mixed_expression_counts_seconds() {
    let bars = vec![bar(1, 100)];
    let mut run = evaluator(r#"(spot - bar(spot,"5m").close)[1]"#);
    let at = |second, paise| spot_at(second, paise).with_feed(bars.clone());
    run.step(&at(1, 110), 1);
    assert_eq!(run.step(&at(2, 120), 2), Value::Price(10));
    assert_eq!(run.step(&at(3, 130), 3), Value::Price(20));
}

#[test]
fn a_candle_series_reads_its_feed_as_a_bar_series_does() {
    let tape = Tape::at(300).with_feed(vec![bar(300, 40)]);
    assert_eq!(once(r#"candles(spot,"5m").close"#, &tape), Value::Price(40));
    let early = Tape::at(299).with_feed(vec![bar(300, 40)]);
    assert_eq!(once(r#"candles(spot,"5m").close"#, &early), Value::Unknown);
}

#[test]
fn a_cross_stays_unknown_while_it_waits_for_a_first_sample() {
    let bars = vec![bar(300, 110)];
    let mut run = evaluator(r#"not (bar(spot,"5m").close crosses_above 1)"#);
    let at = |second| Tape::at(second).with_feed(bars.clone());
    assert_eq!(run.step(&at(1), 1), Value::Unknown);
    assert_eq!(run.step(&at(2), 2), Value::Unknown);
}
