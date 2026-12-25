use super::*;
use crate::whatif::decay::Cells;
use crate::whatif::decay::tests::{decays, market, near, true_market};
use crate::whatif::judge::Missed;
use time::macros::date;

#[test]
fn a_market_whose_smile_stands_still_is_trusted_in_every_part() {
    let days = true_market();
    let left: Vec<usize> = days.iter().map(|day| day.days_left).collect();
    assert_eq!(left, [1, 0].repeat(6));
    let found = verdicts(days, 200);
    assert_eq!(found.len(), 2 * 4 * 2 * 2);
    let out_of_reach = |part: &&Verdict| {
        (part.days_left, part.part, part.strikes) == (0, Part::Last, Strikes::FurtherOut)
    };
    assert_eq!(found.iter().filter(out_of_reach).count(), 2);
    for part in found.iter().filter(|part| !out_of_reach(part)) {
        let (ratio, [low, high]) = (part.ratio.unwrap(), part.range.unwrap());
        assert!(low <= ratio && ratio <= high, "{part:?}");
        assert!(part.share.unwrap() > 0.0 && part.share.unwrap() < 1.0);
        let pairs = part.strikes == Strikes::AtTheMoney;
        assert!(part.options == 12 || !pairs, "{part:?}");
        if part.rule == MOVES {
            assert_eq!(part.outcome, Outcome::Trusted, "{part:?}");
            let wide = part.days_left == 0 && part.part == Part::Last;
            let off = if wide { 0.03 } else { 0.01 };
            assert!(ratio.abs() < off, "{part:?}");
            assert!((ratio - part.lean.unwrap()).abs() < 0.02, "{part:?}");
            assert!(part.as_traded.unwrap().abs() < 0.01, "{part:?}");
        } else {
            assert_eq!(part.lean, None);
        }
    }
}

#[test]
fn a_clock_a_fifth_too_fast_in_the_morning_fails_there_and_nowhere_else() {
    let found = verdicts(&decays(&market(1.0 / 1.2)), 200);
    let by_m = found
        .iter()
        .filter(|part| part.rule == MOVES && part.days > 0);
    for part in by_m {
        let morning = part.part == Part::Morning;
        let expected = match (morning, part.strikes, part.days_left) {
            (true, Strikes::AtTheMoney, 0) => 0.13,
            (true, Strikes::AtTheMoney, _) => 0.15,
            (true, Strikes::FurtherOut, _) => 0.12,
            (false, ..) => 0.0,
        };
        assert!((part.ratio.unwrap() - expected).abs() < 0.03, "{part:?}");
        let outcome = [Outcome::Trusted, Outcome::Failed][usize::from(morning)];
        assert_eq!(part.outcome, outcome, "{part:?}");
    }
}

#[test]
fn a_ratio_is_the_errors_over_time_s_part_and_a_range_over_both_limits_is_not_known() {
    let of = |ratio, low, high| Outcome::of(Some(ratio), Some([low, high]));
    assert_eq!(of(0.10, 0.02, 0.18), Outcome::Trusted);
    assert_eq!(of(-0.10, -0.18, -0.02), Outcome::Trusted);
    assert_eq!(of(0.11, 0.02, 0.20), Outcome::Failed);
    assert_eq!(of(-0.11, -0.20, 0.05), Outcome::Failed);
    assert_eq!(of(0.0, -0.11, 0.11), Outcome::NotKnown);
    assert_eq!(of(0.3, -0.11, 0.5), Outcome::NotKnown);
    assert_eq!(Outcome::of(None, None), Outcome::NotKnown);
    let day = |date, movement, errors, time| DecayOfDay {
        date,
        days_left: 0,
        parts: Cells::from([(
            (Part::Morning, Strikes::AtTheMoney),
            Sums {
                options: 2,
                time_value: 50.0,
                movement,
                lean: 1.5,
                errors,
                as_traded: [0.6, 0.0],
                time,
                ..Sums::default()
            },
        )]),
        still_hours: Cells::new(),
        missed: Missed::new(),
    };
    let days = [
        day(date!(2023 - 03 - 02), -0.004, [1.0, 3.0], [10.0, 20.0]),
        day(date!(2023 - 03 - 09), 0.001, [2.0, -1.0], [20.0, 20.0]),
    ];
    let found = verdicts(&days, 50);
    let held = |part: &&Verdict| part.days > 0;
    let held: Vec<&Verdict> = found.iter().filter(held).collect();
    assert_eq!(held.len(), 2);
    let [m, k] = [held[0], held[1]];
    near(m.ratio.unwrap(), 3.0 / 30.0);
    near(k.ratio.unwrap(), 2.0 / 40.0);
    near(m.share.unwrap(), 30.0 / 100.0);
    near(m.as_traded.unwrap(), 1.2 / 30.0);
    near(m.movement.unwrap(), -0.0015);
    near(m.on_falls.unwrap(), 1.0 / 10.0);
    near(k.on_falls.unwrap(), 3.0 / 20.0);
    near(k.on_rises.unwrap(), -1.0 / 20.0);
    near(m.lean.unwrap(), 3.0 / 30.0);
    assert_eq!(k.lean, None);
    assert_eq!((m.options, m.days), (4, 2));
    let [low, high] = k.range.unwrap();
    near(low, -1.0 / 20.0);
    near(high, 3.0 / 20.0);
    let empty = found.iter().filter(|part| part.days == 0);
    assert!(empty.clone().all(|part| part.outcome == Outcome::NotKnown));
}

#[test]
fn k_takes_m_s_place_only_when_it_is_nearer_further_out_in_every_part() {
    let of = |strikes, days_left, part, rule, ratio| Verdict {
        days_left,
        part,
        strikes,
        rule,
        days: 3,
        options: 6,
        ratio: Some(ratio),
        range: None,
        share: None,
        as_traded: None,
        movement: None,
        on_falls: None,
        on_rises: None,
        lean: None,
        outcome: Outcome::Trusted,
    };
    let mut found = Vec::new();
    for days_left in NEAR {
        for part in Part::ALL {
            found.push(of(Strikes::AtTheMoney, days_left, part, 0, 0.0));
            found.push(of(Strikes::AtTheMoney, days_left, part, 1, 0.3));
            found.push(of(Strikes::FurtherOut, days_left, part, 0, 0.05));
            found.push(of(Strikes::FurtherOut, days_left, part, 1, -0.04));
        }
    }
    assert_eq!(rule_used(&found), "k");
    let last = found.len() - 1;
    found[last].ratio = Some(-0.05);
    assert_eq!(rule_used(&found), "m");
    found[last].ratio = None;
    assert_eq!(rule_used(&found), "m");
    assert_eq!(rule_used(&[]), "m");
}
