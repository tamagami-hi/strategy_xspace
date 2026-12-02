use crate::expr::support::{DAY_ONE, Tape, bar, evaluator};
use crate::expr::{Bar, Value};

const U: Value = Value::Unknown;
const T: Value = Value::Bool(true);
const F: Value = Value::Bool(false);

fn price(paise: i64) -> Value {
    Value::Price(paise)
}

struct Day {
    yesterday: (i64, i64),
    feeds: (Vec<Bar>, Vec<Bar>),
}

impl Day {
    fn read(&self, text: &str, seconds: &[(u64, Option<i64>)]) -> Vec<Value> {
        let mut run = evaluator(text);
        run.warm_up(0, &[bar(500, self.yesterday.0)]);
        run.warm_up(1, &[bar(500, self.yesterday.1)]);
        run.start_day();
        seconds
            .iter()
            .map(|(after, spot)| {
                let at = DAY_ONE + after;
                let tape = Tape::at(at)
                    .with_feed(self.feeds.0.clone())
                    .with_feed(self.feeds.1.clone());
                let tape = match spot {
                    Some(paise) => tape.with_spot(*paise),
                    None => tape,
                };
                run.step(&tape, at)
            })
            .collect()
    }
}

#[test]
fn a_slower_feed_still_gives_yesterday_s_bar_at_a_faster_feed_s_first_close() {
    let day = Day {
        yesterday: (100, 95),
        feeds: (
            vec![
                bar(DAY_ONE + 60, 130),
                bar(DAY_ONE + 120, 140),
                bar(DAY_ONE + 300, 150),
            ],
            vec![bar(DAY_ONE + 300, 100)],
        ),
    };
    let gap = r#"bar(spot, "1m").close - bar(future("current"), "5m").close"#;
    let seconds = [0, 59, 60, 61, 120, 299, 300, 301].map(|after| (after, None));
    let held = [
        U,
        U,
        price(35),
        price(35),
        price(45),
        price(45),
        price(50),
        price(50),
    ];
    assert_eq!(day.read(gap, &seconds), held);
    let before = [U, U, U, U, price(35), price(35), price(45), price(45)];
    assert_eq!(day.read(&format!("({gap})[1]"), &seconds), before);
}

#[test]
fn a_second_read_crosses_a_held_bar_value_at_its_own_second_only() {
    let day = Day {
        yesterday: (100, 120),
        feeds: (
            vec![bar(DAY_ONE + 60, 100), bar(DAY_ONE + 120, 130)],
            vec![bar(DAY_ONE + 60, 120), bar(DAY_ONE + 120, 130)],
        ),
    };
    let middle = r#"(bar(spot, "1m").close + bar(future("current"), "1m").close) / 2"#;
    let text = format!("spot crosses_above {middle}");
    let seconds = [
        (60, Some(105)),
        (61, Some(108)),
        (62, Some(112)),
        (63, Some(115)),
        (64, Some(109)),
        (65, Some(111)),
        (120, Some(125)),
        (121, Some(131)),
    ];
    assert_eq!(day.read(&text, &seconds), [U, F, T, F, F, T, F, T]);
}

#[test]
fn first_known_reads_the_second_read_until_the_bar_value_s_first_close() {
    let day = Day {
        yesterday: (100, 95),
        feeds: (vec![bar(DAY_ONE + 60, 130)], vec![bar(DAY_ONE + 60, 100)]),
    };
    let text = r#"first_known(bar(spot, "1m").close + bar(future("current"), "1m").close, spot)"#;
    let seconds = [
        (0, Some(1_000)),
        (59, Some(1_010)),
        (60, Some(1_020)),
        (61, Some(1_030)),
    ];
    let wanted = [price(1_000), price(1_010), price(230), price(230)];
    assert_eq!(day.read(text, &seconds), wanted);
}
