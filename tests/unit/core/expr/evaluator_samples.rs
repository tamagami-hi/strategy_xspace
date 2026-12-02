use crate::expr::support::{DAY_ONE, Tape, bar, evaluator};
use crate::expr::{Bar, Value};

const U: Value = Value::Unknown;
const T: Value = Value::Bool(true);
const F: Value = Value::Bool(false);
const THIRTY: Value = Value::Price(30);

fn price(paise: i64) -> Value {
    Value::Price(paise)
}

fn prices(paise: [Option<i64>; 8]) -> [Value; 8] {
    paise.map(|known| known.map_or(U, price))
}

const SPOTS: [Option<i64>; 8] = [
    Some(110),
    Some(120),
    Some(90),
    Some(130),
    None,
    Some(150),
    Some(160),
    Some(170),
];

fn each_second(text: &str) -> [Value; 8] {
    let mut run = evaluator(text);
    let bars = vec![bar(3, 100), bar(6, 200)];
    let mut second = 0;
    SPOTS.map(|spot| {
        second += 1;
        let tape = Tape::at(second).with_feed(bars.clone());
        let tape = match spot {
            Some(paise) => tape.with_spot(paise),
            None => tape,
        };
        run.step(&tape, second)
    })
}

#[test]
fn an_expression_over_a_second_read_takes_a_sample_every_second_as_before() {
    let gap = r#"spot - bar(spot, "1m").close"#;
    let worked = [
        (
            gap.to_string(),
            prices([
                None,
                None,
                Some(-10),
                Some(30),
                None,
                Some(-50),
                Some(-40),
                Some(-30),
            ]),
        ),
        (
            format!("({gap})[1]"),
            prices([
                None,
                None,
                None,
                Some(-10),
                Some(30),
                None,
                Some(-50),
                Some(-40),
            ]),
        ),
        (
            format!("lowest({gap}, 3s)"),
            prices([
                None,
                None,
                None,
                Some(-10),
                Some(-10),
                Some(-10),
                Some(-50),
                Some(-50),
            ]),
        ),
        (
            format!("last_when(spot > 1, {gap}, 3s)"),
            prices([
                None,
                None,
                None,
                None,
                Some(30),
                Some(30),
                Some(-50),
                Some(-40),
            ]),
        ),
        (
            r#"at_lowest(spot, bar(spot, "1m").close, 3s)"#.to_string(),
            prices([
                None,
                None,
                None,
                Some(100),
                Some(100),
                Some(100),
                Some(100),
                Some(200),
            ]),
        ),
        (
            r#"first_known(spot, bar(spot, "1m").close)"#.to_string(),
            prices([
                Some(110),
                Some(120),
                Some(90),
                Some(130),
                Some(100),
                Some(150),
                Some(160),
                Some(170),
            ]),
        ),
        (
            r#"spot crosses_above bar(spot, "1m").close"#.to_string(),
            [U, U, U, T, U, U, F, F],
        ),
        (
            r#"spot > 1 and bar(spot, "1m").close > 1"#.to_string(),
            [U, U, F, F, F, T, T, T],
        ),
    ];
    for (text, wanted) in worked {
        assert_eq!(each_second(&text), wanted, "{text}");
    }
    let average = [
        None,
        Some(115.0),
        Some(105.0),
        Some(110.0),
        None,
        None,
        Some(155.0),
        Some(165.0),
    ];
    let average = average.map(|known| known.map_or(U, Value::Number));
    assert_eq!(each_second("sma(spot, 2)"), average);
}

fn two_feeds(today: [(Bar, Bar); 2]) -> impl Fn(u64) -> Tape {
    let first: Vec<Bar> = today.iter().map(|pair| pair.0).collect();
    let second: Vec<Bar> = today.iter().map(|pair| pair.1).collect();
    move |at| {
        Tape::at(at)
            .with_feed(first.clone())
            .with_feed(second.clone())
    }
}

const SECONDS: [u64; 7] = [0, 1, 59, 60, 61, 120, 121];

fn over_a_new_day(text: &str, yesterday: (i64, i64), today: [(Bar, Bar); 2]) -> [Value; 7] {
    let mut run = evaluator(text);
    run.warm_up(0, &[bar(500, yesterday.0)]);
    run.warm_up(1, &[bar(500, yesterday.1)]);
    run.start_day();
    let at = two_feeds(today);
    SECONDS.map(|after| run.step(&at(DAY_ONE + after), DAY_ONE + after))
}

#[test]
fn at_lowest_over_two_bar_feeds_never_takes_yesterday_s_held_bars_as_today_s_sample() {
    let text = r#"at_lowest(bar(straddle("atm"), "1m").close, bar(spot, "1m").close, 30m)"#;
    let today = [
        (bar(DAY_ONE + 60, 200), bar(DAY_ONE + 60, 6_000)),
        (bar(DAY_ONE + 120, 210), bar(DAY_ONE + 120, 6_100)),
    ];
    let found = over_a_new_day(text, (100, 5_000), today);
    assert_eq!(found, [U, U, U, U, U, price(6_000), price(6_000)]);
}

#[test]
fn a_value_worked_from_two_bar_feeds_takes_a_sample_only_when_one_of_its_bars_closes() {
    let gap = r#"bar(spot, "1m").close - bar(future("current"), "1m").close"#;
    let today = [
        (bar(DAY_ONE + 60, 130), bar(DAY_ONE + 60, 100)),
        (bar(DAY_ONE + 120, 110), bar(DAY_ONE + 120, 100)),
    ];
    let worked = [
        (
            gap.to_string(),
            [U, U, U, THIRTY, THIRTY, price(10), price(10)],
        ),
        (format!("({gap})[1]"), [U, U, U, U, U, THIRTY, THIRTY]),
        (
            format!("lowest({gap}, 10m)"),
            [U, U, U, U, U, THIRTY, THIRTY],
        ),
        (format!("ago({gap}, 1m)"), [U, U, U, U, U, THIRTY, THIRTY]),
        (format!("{gap} crosses_above 0.2"), [U, U, U, U, F, F, F]),
    ];
    for (text, wanted) in worked {
        assert_eq!(over_a_new_day(&text, (100, 95), today), wanted, "{text}");
    }
    let average = over_a_new_day(&format!("sma({gap}, 2)"), (100, 95), today);
    assert_eq!(
        average,
        [U, U, U, U, U, Value::Number(20.0), Value::Number(20.0)]
    );
}
