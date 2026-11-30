use crate::expr::support::{Tape, compiled};
use crate::expr::{
    Above, Anchor, Compared, FutureSlot, OperandClock, OptionRef, Relation, Side, Source, Strike,
    Value, ValueType,
};

const STRIKE: i64 = 2_500_000;

fn only(text: &str) -> Compared {
    let program = compiled(text);
    let found = program.comparisons();
    assert_eq!(found.len(), 1, "{text}");
    found[0].clone()
}

fn left_anchor(text: &str) -> Option<Anchor> {
    only(&format!("{text} > 1")).left.anchor
}

fn exact(side: Side) -> OptionRef {
    OptionRef {
        strike: Strike::Exact(STRIKE),
        side,
    }
}

#[test]
fn the_fifty_five_minute_line_is_one_crossing_on_the_atm_straddle() {
    let part = only(r#"straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3300)"#);
    assert_eq!(part.relation, Relation::CrossesAbove);
    assert_eq!(part.left.text, r#"straddle("atm")"#);
    assert_eq!(part.right.text, r#"1.02 * ema(straddle("atm"), 3300)"#);
    assert_eq!(part.left.anchor, Some(Anchor::AtmStraddle));
    assert_eq!(part.right.anchor, Some(Anchor::AtmStraddle));
    assert!(part.left.is_anchor_read);
    assert!(!part.right.is_anchor_read);
    assert_eq!(part.right.clock, OperandClock::Second);
    assert_eq!(part.anchor(), Some(&Anchor::AtmStraddle));
    assert!(part.is_drawn());
    assert!(part.above.is_empty());
}

#[test]
fn each_read_names_the_chart_whose_units_it_has() {
    let call = exact(Side::Call);
    let put = exact(Side::Put);
    let cases = [
        ("spot", Some(Anchor::Spot)),
        ("vix", Some(Anchor::Vix)),
        (r#"vix("BANKNIFTY")"#, None),
        (r#"straddle("atm")"#, Some(Anchor::AtmStraddle)),
        (
            r#"straddle("strike:25000")"#,
            Some(Anchor::Straddle(STRIKE)),
        ),
        (r#"straddle("atm+1")"#, None),
        (r#"straddle("min")"#, None),
        (r#"straddle_vwap("atm")"#, Some(Anchor::AtmStraddle)),
        (
            r#"straddle_vwap("strike:25000")"#,
            Some(Anchor::Straddle(STRIKE)),
        ),
        (
            r#"option("strike:25000", "CE")"#,
            Some(Anchor::Option(call)),
        ),
        (
            r#"option("strike:25000", "CE").ltp"#,
            Some(Anchor::Option(call)),
        ),
        (
            r#"option("strike:25000", "CE").bid"#,
            Some(Anchor::Option(call)),
        ),
        (
            r#"option("strike:25000", "PE").ask"#,
            Some(Anchor::Option(put)),
        ),
        (
            r#"option("strike:25000", "PE").mid"#,
            Some(Anchor::Option(put)),
        ),
        (
            r#"option("strike:25000", "PE").iv"#,
            Some(Anchor::OptionIv(put)),
        ),
        (r#"option("strike:25000", "PE").delta"#, None),
        (r#"option("atm", "CE")"#, None),
        (r#"option("atm+2", "PE").ltp"#, None),
        ("atm_iv", Some(Anchor::AtmIv)),
        (
            r#"future("current")"#,
            Some(Anchor::Future(FutureSlot::Current)),
        ),
        (
            r#"future("far").ltp"#,
            Some(Anchor::Future(FutureSlot::Far)),
        ),
        (r#"leg("l1").premium"#, Some(Anchor::Leg("l1".into()))),
        (r#"leg("l1").pnl"#, None),
        ("mtm", Some(Anchor::Mtm)),
        ("combined_premium", None),
    ];
    for (text, anchor) in cases {
        assert_eq!(left_anchor(text), anchor, "{text}");
    }
}

#[test]
fn a_level_indicator_keeps_its_inputs_anchor() {
    let kept = [
        "sma(spot, 3)",
        "ema(spot, 3)",
        "wma(spot, 3)",
        "lowest(spot, 5m)",
        "highest(spot, 5m)",
        "ago(spot, 5m)",
        "spot[3]",
        "bollinger(spot, 20, 2).upper",
        "bollinger(spot, 20, 2).lower",
        r#"donchian(bar(spot, "1m"), 20).upper"#,
        r#"supertrend(bar(spot, "1m"), 10, 3).line"#,
        "opening_range(spot, 09:15:00, 09:30:00).high",
        r#"pivot(spot, "classic").r1"#,
        r#"bar(spot, "1m").close"#,
        r#"bar(spot, "1m").open"#,
        r#"vwap(bar(spot, "1m"))"#,
        "2 * sma(spot, 3)",
        r#"sma(spot, 3) * param("fast")"#,
        "sma(spot, 3) / 2",
        "spot + 100",
        "100 - spot",
        "spot - ema(spot, 3)",
        "(spot + ema(spot, 3)) / 2",
    ];
    for text in kept {
        assert_eq!(left_anchor(text), Some(Anchor::Spot), "{text}");
    }
}

#[test]
fn every_other_indicator_or_combination_drops_the_anchor() {
    let dropped = [
        r#"atr(bar(spot, "1m"), 14)"#,
        "rsi(spot, 14)",
        "macd(spot, 3, 5, 2).line",
        r#"adx(bar(spot, "1m"), 14).adx"#,
        r#"stoch(bar(spot, "1m"), 5, 3, 3).k"#,
        "realised_vol(spot, 5, 1m)",
        r#"supertrend(bar(spot, "1m"), 10, 3).direction"#,
        r#"bar(spot, "1m").volume"#,
        "-spot",
        "spot * spot",
        "2 / spot",
        "spot + vix",
        r#"spot - straddle("atm")"#,
    ];
    for text in dropped {
        assert_eq!(left_anchor(text), None, "{text}");
    }
}

#[test]
fn a_comparison_is_drawn_on_one_anchor_or_on_a_chart_of_its_own() {
    let own = only("rsi(spot, 14) < 30");
    assert_eq!(own.anchor(), None);
    assert!(own.is_drawn());
    let pair = only(r#"option("strike:25000", "CE") > option("strike:25000", "PE")"#);
    assert_eq!(pair.anchor(), None);
    assert!(pair.is_drawn());
    let level = only("spot > 25000");
    assert_eq!(level.anchor(), Some(&Anchor::Spot));
    assert_eq!(level.right.clock, OperandClock::Constant);
    assert_eq!(level.right.anchor, None);
    let vwap = only(r#"straddle("atm") > straddle_vwap("atm")"#);
    assert_eq!(vwap.anchor(), Some(&Anchor::AtmStraddle));
}

#[test]
fn times_texts_and_conditions_are_listed_and_not_drawn() {
    let time = only("time > 10:00:00");
    assert_eq!(time.left.ty, ValueType::Time);
    assert_eq!(time.left.clock, OperandClock::Scalar);
    assert!(!time.is_drawn());
    let weekday = only(r#"weekday == "tue""#);
    assert_eq!(weekday.relation, Relation::Equal);
    assert!(!weekday.is_drawn());
}

#[test]
fn an_operand_on_bars_names_its_feed() {
    let program = compiled(r#"bar(spot, "5m").close > sma(spot, 3)"#);
    let part = &program.comparisons()[0];
    assert_eq!(part.left.clock, OperandClock::Bars(0));
    assert_eq!(program.bar_feeds()[0].source, Source::Spot);
    assert_eq!(part.right.clock, OperandClock::Second);
}

#[test]
fn texts_are_cut_as_they_were_written() {
    let part = only("  spot   >=  sma( spot , 3 )  ");
    assert_eq!(part.relation, Relation::GreaterEqual);
    assert_eq!(part.left.text, "spot");
    assert_eq!(part.right.text, "sma( spot , 3 )");
    assert_eq!(part.text, "spot   >=  sma( spot , 3 )");
    let grouped = only("(spot + 1) * 2 <= 3");
    assert_eq!(grouped.left.text, "(spot + 1) * 2");
    assert_eq!(grouped.right.text, "3");
    let lagged = only(r#"option("strike:25000", "CE")[2].ask != 5"#);
    assert_eq!(lagged.left.text, r#"option("strike:25000", "CE")[2].ask"#);
    assert_eq!(lagged.relation, Relation::NotEqual);
    let below = only(r#"spot crosses_below lowest(spot, 5m)"#);
    assert_eq!(below.relation, Relation::CrossesBelow);
    assert_eq!(below.right.text, "lowest(spot, 5m)");
}

#[test]
fn each_part_knows_the_logic_above_it() {
    let program = compiled("(spot > 1 and vix < 2) or not (mtm >= 3)");
    let parts = program.comparisons();
    let texts: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
    assert_eq!(texts, ["spot > 1", "vix < 2", "mtm >= 3"]);
    let [first, second, third] = [&parts[0], &parts[1], &parts[2]];
    let [Above::And(beside), Above::Or(negated)] = first.above[..] else {
        panic!("{:?}", first.above);
    };
    assert_eq!(beside, second.slot);
    assert_eq!(
        second.above,
        vec![Above::And(first.slot), Above::Or(negated)]
    );
    let [Above::Not, Above::Or(both)] = third.above[..] else {
        panic!("{:?}", third.above);
    };
    let mut evaluator = program.evaluator();
    let mut tape = Tape::at(1).with_spot(200);
    tape.vix = vec![(None, 1.0)];
    tape.mtm = Some(500);
    assert_eq!(evaluator.step(&tape, 1), Value::Bool(true));
    assert_eq!(evaluator.value(both), &Value::Bool(true));
    assert_eq!(evaluator.value(negated), &Value::Bool(false));
    assert_eq!(evaluator.value(third.slot), &Value::Bool(true));
    assert_eq!(third.relation, Relation::GreaterEqual);
    assert_eq!(second.relation, Relation::Less);
    assert_eq!(first.relation, Relation::Greater);
}

#[test]
fn a_comparison_of_two_conditions_is_one_part() {
    let program = compiled("(spot > 1) == (vix > 2)");
    assert_eq!(program.comparisons().len(), 1);
    assert!(!program.comparisons()[0].is_drawn());
    assert!(compiled("spot + 1").comparisons().is_empty());
}

#[test]
fn the_evaluator_reads_each_operand_after_a_step() {
    let program = compiled(r#"spot > 2 * sma(spot, 1)"#);
    let part = &program.comparisons()[0];
    let mut evaluator = program.evaluator();
    assert_eq!(evaluator.value(part.right.slot), &Value::Unknown);
    let first = evaluator.step(&Tape::at(1).with_spot(1_000), 1);
    assert_eq!(first, Value::Bool(false));
    assert_eq!(evaluator.value(part.left.slot), &Value::Price(1_000));
    assert_eq!(evaluator.value(part.right.slot), &Value::Number(2_000.0));
    assert_eq!(evaluator.value(part.slot), &Value::Bool(false));
    assert!(evaluator.sampled(part.left.slot));
    let constant = compiled("spot > 7").comparisons()[0].right.slot;
    let ready = compiled("spot > 7").evaluator();
    assert_eq!(ready.value(constant), &Value::Price(700));
}

#[test]
fn a_bar_operand_is_sampled_only_when_its_bar_closes() {
    use crate::expr::support::bar;
    let program = compiled(r#"bar(spot, "1m").close > 3"#);
    let part = &program.comparisons()[0];
    let mut evaluator = program.evaluator();
    let open = Tape::at(30).with_spot(500).with_feed(Vec::new());
    evaluator.step(&open, 30);
    assert!(!evaluator.sampled(part.left.slot));
    let closed = Tape::at(60).with_spot(500).with_feed(vec![bar(60, 500)]);
    evaluator.step(&closed, 60);
    assert!(evaluator.sampled(part.left.slot));
    assert_eq!(evaluator.value(part.left.slot), &Value::Price(500));
}
