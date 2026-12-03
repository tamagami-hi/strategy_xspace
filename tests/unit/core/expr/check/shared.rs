use crate::expr::op::{Clock, Op};
use crate::expr::support::{Tape, compiled, evaluator};
use crate::expr::{Compared, Value};

const DROP: &str = "spot < ago(spot, 3s)";
const LADDER: &str = "spot crosses_above 1.02 * first_known(ema(spot, 5), ema(spot, 3))";
const SPOTS: [i64; 16] = [
    100, 98, 97, 104, 90, 92, 101, 99, 120, 80, 95, 96, 130, 70, 71, 140,
];

fn counted(text: &str, wanted: fn(&Op) -> bool) -> usize {
    let program = compiled(text);
    program.slots.iter().filter(|slot| wanted(&slot.op)).count()
}

fn tape(second: u64) -> Tape {
    Tape::at(second).with_spot(SPOTS[(second as usize - 1) % SPOTS.len()])
}

fn pair() -> String {
    let held = format!("last_when({DROP}, 1, 30s) > 0");
    let exited = format!("{held} and {LADDER}");
    format!(
        "{held} and {LADDER} and first_known(ago(last_when({exited}, 1, 30s), 2s), 0) < 1 and spot < last_when(({DROP}) and first_known(last_when({DROP}, 1, 30s), 0) < 1, spot, 30s)"
    )
}

#[test]
fn a_sub_expression_written_twice_is_one_slot() {
    let twice = format!("{DROP} and ({DROP} or spot > 1)");
    assert_eq!(counted(&twice, |op| matches!(op, Op::Lookback(..))), 1);
    assert_eq!(counted(&twice, |op| matches!(op, Op::Price(..))), 1);
    assert_eq!(counted(&pair(), |op| matches!(op, Op::Lookback(..))), 2);
    assert_eq!(counted(&pair(), |op| matches!(op, Op::Indicator(..))), 2);
    assert_eq!(counted(&pair(), |op| matches!(op, Op::Crosses(..))), 1);
}

#[test]
fn each_copy_keeps_its_own_words_and_reads_the_shared_slot() {
    let program = compiled("spot < ago(spot, 3s) and (spot<ago(spot,3s))");
    let parts = program.comparisons();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].text, "spot < ago(spot, 3s)");
    assert_eq!(parts[1].text, "spot<ago(spot,3s)");
    assert_eq!(parts[1].right.text, "ago(spot,3s)");
    assert_eq!(parts[0].slot, parts[1].slot);
    assert_eq!(parts[0].right.slot, parts[1].right.slot);
}

fn alone(text: &str, seconds: u64) -> Vec<Value> {
    let mut own = evaluator(text);
    (1..=seconds)
        .map(|second| own.step(&tape(second), second))
        .collect()
}

fn read(parts: &[Compared], at: usize) -> Vec<(String, usize)> {
    let part = &parts[at];
    let rungs = part.left.rungs.iter().chain(&part.right.rungs);
    let rungs = rungs.map(|rung| (rung.text.clone(), rung.slot));
    [
        (part.text.clone(), part.slot),
        (part.left.text.clone(), part.left.slot),
        (part.right.text.clone(), part.right.slot),
    ]
    .into_iter()
    .chain(rungs)
    .collect()
}

#[test]
fn every_value_a_level_reads_is_its_own_words_evaluated_alone() {
    let text = pair();
    let program = compiled(&text);
    let parts = program.comparisons().to_vec();
    let mut shared = program.evaluator();
    let seconds = 3 * SPOTS.len() as u64;
    let mut seen: Vec<Vec<Value>> = Vec::new();
    for second in 1..=seconds {
        shared.step(&tape(second), second);
        let all = (0..parts.len()).flat_map(|at| read(&parts, at));
        seen.push(all.map(|(_, slot)| shared.value(slot).clone()).collect());
    }
    let words: Vec<String> = (0..parts.len())
        .flat_map(|at| read(&parts, at))
        .map(|(words, _)| words)
        .collect();
    for (column, words) in words.iter().enumerate() {
        let own = alone(words, seconds);
        let kept: Vec<Value> = seen.iter().map(|row| row[column].clone()).collect();
        assert_eq!(kept, own, "{words}");
    }
}

#[test]
fn the_same_field_of_two_bar_feeds_stays_two_slots() {
    let program = compiled(r#"bar(spot, "1m").close < bar(spot, "5m").close"#);
    let clocks: Vec<Clock> = program
        .slots
        .iter()
        .filter(|slot| matches!(slot.op, Op::BarField(..)))
        .map(|slot| slot.clock)
        .collect();
    assert_eq!(clocks, vec![Clock::Feed(0), Clock::Feed(1)]);
}

#[test]
fn lookbacks_of_different_spans_stay_apart_and_read_as_alone() {
    let text = "spot < ago(spot, 3s) and spot < ago(spot, 4s)";
    assert_eq!(counted(text, |op| matches!(op, Op::Lookback(..))), 2);
    let program = compiled(text);
    let parts = program.comparisons().to_vec();
    let mut shared = program.evaluator();
    let seconds = 2 * SPOTS.len() as u64;
    let mut seen: Vec<Vec<Value>> = vec![Vec::new(); parts.len()];
    for second in 1..=seconds {
        shared.step(&tape(second), second);
        for (at, part) in parts.iter().enumerate() {
            seen[at].push(shared.value(part.slot).clone());
        }
    }
    for (at, part) in parts.iter().enumerate() {
        assert_eq!(seen[at], alone(&part.text, seconds), "{}", part.text);
    }
}
