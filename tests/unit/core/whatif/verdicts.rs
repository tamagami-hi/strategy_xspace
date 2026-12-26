use super::*;
use crate::whatif::decay::Cells;
use crate::whatif::decay::tests::{decays, drifting_market, market, near, true_market};
use crate::whatif::judge::Missed;
use crate::whatif::made::Truth;
use crate::whatif::span::Traded;
use time::macros::date;

#[test]
fn a_market_whose_smile_stands_still_is_trusted_in_every_part() {
    let days = true_market();
    let left: Vec<usize> = days.iter().map(|day| day.days_left).collect();
    assert_eq!(left, [1, 0].repeat(10));
    let found = verdicts(days, |day| &day.parts, 200);
    assert_eq!(found.len(), (4 + 2) * 2 * 2);
    let out_of_reach = |part: &&Verdict| {
        (part.days_left, part.part, part.strikes) == (0, Part::Last, Strikes::FurtherOut)
    };
    assert_eq!(found.iter().filter(out_of_reach).count(), 2);
    for part in found.iter().filter(|part| !out_of_reach(part)) {
        let ratio = part.over_many_days.off_by.unwrap();
        for figure in [part.over_many_days, part.back_where_it_was] {
            let (off_by, [low, high]) = (figure.off_by.unwrap(), figure.range.unwrap());
            assert!(low <= off_by && off_by <= high, "{part:?}");
            assert!(part.rule != MOVES || figure.is_trusted(), "{part:?}");
            assert!(part.rule != MOVES || off_by.abs() < 0.02, "{part:?}");
        }
        assert!(part.share.unwrap() > 0.0 && part.share.unwrap() < 1.0);
        let pairs = part.strikes == Strikes::AtTheMoney;
        assert!(part.options == 20 || !pairs, "{part:?}");
        assert!(part.traded <= part.options && part.traded > 0, "{part:?}");
        if part.rule == MOVES {
            assert!((ratio - part.lean.unwrap()).abs() < 0.02, "{part:?}");
            assert!(part.as_traded.unwrap().abs() < 0.02, "{part:?}");
        } else {
            assert_eq!(part.lean, None);
        }
    }
}

#[test]
fn a_clock_a_fifth_too_fast_in_the_morning_fails_there_and_nowhere_else() {
    let found = verdicts(&decays(&market(1.0 / 1.2)), |day| &day.parts, 200);
    let by_m = found
        .iter()
        .filter(|part| part.rule == MOVES && part.days > 0);
    for part in by_m {
        let morning = part.part == Part::Morning;
        let (expected, within) = match (part.part, part.strikes) {
            (Part::Morning, Strikes::AtTheMoney) => (0.13, 0.03),
            (Part::Morning, Strikes::FurtherOut) => (0.12, 0.03),
            (Part::Night, _) => (-0.05, 0.02),
            _ => (0.0, 0.01),
        };
        let outcome = [Outcome::Trusted, Outcome::Failed][usize::from(morning)];
        for figure in [part.over_many_days, part.back_where_it_was] {
            let off = (figure.off_by.unwrap() - expected).abs();
            assert!(off < within, "{part:?}");
            assert_eq!(figure.outcome, outcome, "{part:?}");
        }
    }
}

#[test]
fn a_volatility_that_drifts_fails_by_the_clock_alone_and_is_trusted_with_its_drift() {
    let days = drifting_market(0.4);
    let clock = verdicts(&days, |day| &day.parts, 200);
    let both = verdicts(&days, |day| &day.with_drift, 200);
    let by_m = |found: &[Verdict]| -> Vec<(Part, Strikes, Outcome)> {
        let held = found
            .iter()
            .filter(|part| part.rule == MOVES && part.days > 0);
        held.map(|part| (part.part, part.strikes, part.back_where_it_was.outcome))
            .collect()
    };
    let (clock, both) = (by_m(&clock), by_m(&both));
    assert_eq!(
        (clock.len(), both.len()),
        (12, 10),
        "no second try at night"
    );
    assert!(
        both.iter().all(|part| part.2 == Outcome::Trusted),
        "{both:?}"
    );
    let failed = clock.iter().filter(|part| part.2 == Outcome::Failed);
    let failed: Vec<Part> = failed.map(|part| part.0).collect();
    let wrong = [Part::Morning, Part::Midday, Part::Day, Part::Night];
    assert_eq!(failed, wrong.map(|part| [part; 2]).concat());
}

#[test]
fn a_wider_range_never_makes_a_part_trusted() {
    let steps = || (-30..=30).map(|step| f64::from(step) / 100.0);
    let mut trusted = 0;
    for off in [-0.10, -0.05, 0.0, 0.09, 0.11] {
        let is_trusted = |low, high| Outcome::of(Some(off), Some([low, high])) == Outcome::Trusted;
        for low in steps() {
            for high in steps().filter(|high| *high >= low) {
                let wider = [(low - 0.01, high), (low, high + 0.01)];
                let helped = wider.map(|(low, high)| is_trusted(low, high));
                assert!(
                    is_trusted(low, high) || helped == [false; 2],
                    "{low} {high}"
                );
                trusted += u32::from(is_trusted(low, high));
            }
        }
    }
    assert!(trusted > 100);
}

#[test]
fn a_ratio_is_the_errors_over_time_s_part_and_a_range_over_both_limits_is_not_known() {
    let of = |ratio, low, high| Outcome::of(Some(ratio), Some([low, high]));
    assert_eq!(of(0.10, 0.02, 0.18), Outcome::Trusted);
    assert_eq!(of(-0.10, -0.18, -0.02), Outcome::Trusted);
    assert_eq!(of(0.09, 0.02, 0.20), Outcome::Trusted);
    assert_eq!(of(0.09, 0.02, 0.21), Outcome::NotKnown);
    assert_eq!(of(0.09, -0.01, 0.40), Outcome::NotKnown);
    assert_eq!(of(-0.09, -0.21, 0.01), Outcome::NotKnown);
    assert_eq!(of(0.11, 0.02, 0.20), Outcome::Failed);
    assert_eq!(of(-0.11, -0.20, -0.01), Outcome::Failed);
    assert_eq!(of(-0.11, -0.20, 0.05), Outcome::NotKnown);
    assert_eq!(of(0.30, 0.0, 0.50), Outcome::NotKnown);
    assert_eq!(of(0.0, -0.11, 0.11), Outcome::NotKnown);
    assert_eq!(of(0.3, -0.11, 0.5), Outcome::NotKnown);
    assert_eq!(Outcome::of(None, None), Outcome::NotKnown);
    let day = |date, movement: f64, errors, time| DecayOfDay {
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
                traded: Traded {
                    options: 1,
                    errors: [0.6, 0.0],
                    clock: [5.0, 0.0],
                    ..Traded::default()
                },
                clock: time,
                time: [9.0, 9.0],
                heights: 100.0 * movement,
            },
        )]),
        with_drift: Cells::new(),
        still_hours: Cells::new(),
        bent: Cells::new(),
        on_the_same: Cells::new(),
        missed: Missed::new(),
    };
    let days = [
        day(date!(2023 - 03 - 02), -0.004, [1.0, 3.0], [10.0, 20.0]),
        day(date!(2023 - 03 - 09), 0.001, [2.0, -1.0], [20.0, 20.0]),
    ];
    let found = verdicts(&days, |day| &day.parts, 50);
    let held = |part: &&Verdict| part.days > 0;
    let held: Vec<&Verdict> = found.iter().filter(held).collect();
    assert_eq!(held.len(), 2);
    let [m, k] = [held[0], held[1]];
    near(m.over_many_days.off_by.unwrap(), 3.0 / 30.0);
    near(k.over_many_days.off_by.unwrap(), 2.0 / 40.0);
    let rest = Figure::of(None, Vec::new());
    assert_eq!(
        (m.back_where_it_was, m.a_fall_adds),
        (rest, None),
        "two days"
    );
    assert_eq!(rest.outcome, Outcome::NotKnown);
    near(m.share.unwrap(), 18.0 / 100.0);
    near(m.as_traded.unwrap(), 1.2 / 10.0);
    assert_eq!((m.traded, k.as_traded), (2, None));
    near(m.movement.unwrap(), -0.0015);
    near(m.on_falls.unwrap(), 1.0 / 10.0);
    near(k.on_falls.unwrap(), 3.0 / 20.0);
    near(k.on_rises.unwrap(), -1.0 / 20.0);
    near(m.lean.unwrap(), 3.0 / 30.0);
    assert_eq!(k.lean, None);
    assert_eq!((m.options, m.days), (4, 2));
    let [low, high] = k.over_many_days.range.unwrap();
    near(low, -1.0 / 20.0);
    near(high, 3.0 / 20.0);
    let empty = found.iter().filter(|part| part.days == 0);
    assert!(empty.clone().all(|part| part.over_many_days == rest));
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
        over_many_days: Figure::of(None, Vec::new()),
        back_where_it_was: Figure::of(Some(ratio), Vec::new()),
        a_fall_adds: None,
        a_rise_adds: None,
        share: None,
        traded: 6,
        as_traded: None,
        movement: None,
        on_falls: None,
        on_rises: None,
        lean: None,
    };
    let mut found = Vec::new();
    for days_left in NEAR {
        for part in Part::judged(days_left).iter().copied() {
            found.push(of(Strikes::AtTheMoney, days_left, part, 0, 0.0));
            found.push(of(Strikes::AtTheMoney, days_left, part, 1, 0.3));
            found.push(of(Strikes::FurtherOut, days_left, part, 0, 0.05));
            found.push(of(Strikes::FurtherOut, days_left, part, 1, -0.04));
        }
    }
    assert_eq!(rule_used(&found), KEEPS);
    let last = found.len() - 1;
    found[last].back_where_it_was.off_by = Some(-0.05);
    assert_eq!(rule_used(&found), MOVES);
    found[last].back_where_it_was.off_by = None;
    assert_eq!(rule_used(&found), MOVES);
    assert_eq!(rule_used(&[]), MOVES);
}

#[test]
fn a_market_that_answers_falls_more_than_rises_leaves_a_right_clock_untrusted_over_many_days_alone()
{
    let mut held = market(1.0);
    held.market.truth = Truth::Height {
        fall: 1.4,
        rise: 0.4,
    };
    held.market.height = 0.0085;
    held.market.tilt = -0.1;
    let days = decays(&held);
    let found = verdicts(&days, |day| &day.parts, 200);
    let whole = |part: &&Verdict| part.rule == MOVES && part.part == Part::Day;
    let whole: Vec<&Verdict> = found.iter().filter(whole).collect();
    assert_eq!(whole.len(), 2);
    for part in whole {
        assert!(!part.over_many_days.is_trusted(), "{part:?}");
        assert!(part.over_many_days.off_by.unwrap() > 0.12, "{part:?}");
        assert!(part.back_where_it_was.is_trusted(), "{part:?}");
        assert!(
            part.back_where_it_was.off_by.unwrap().abs() < 0.02,
            "{part:?}"
        );
        let [fall, rise] = [part.a_fall_adds, part.a_rise_adds].map(Option::unwrap);
        assert!(fall > 0.0 && rise < 0.0, "{part:?}");
        assert!((fall / rise + 1.4 / 0.4).abs() < 0.5, "{part:?}");
    }
}
