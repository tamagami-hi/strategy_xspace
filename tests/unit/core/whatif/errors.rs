use super::*;
use crate::whatif::cells::tests::{judged, market};
use crate::whatif::judge::Missed;
use crate::whatif::spot::Minutes;

struct Fixed(Shape, f64, Option<f64>);

impl Dialled for Fixed {
    fn shape(&self) -> Shape {
        self.0
    }

    fn alone(&self, _: Key) -> Option<Alone> {
        let time = self.1;
        Some(Alone {
            time,
            drift: 0.0,
            bend: None,
        })
    }

    fn dial(&self, _: Key) -> Option<Dial> {
        self.2.map(|dial| Dial::One { dial })
    }
}

#[test]
fn a_blend_of_nothing_errs_as_m_and_a_whole_one_as_k_and_every_option_is_in_one_row() {
    let held = market();
    let day = judged(&held, 0);
    let rules: [&dyn Dialled; 2] = [
        &Fixed(Shape::Blend, 0.0, Some(0.0)),
        &Fixed(Shape::Blend, 1.0, Some(1.0)),
    ];
    let errors = day_errors(&day, 1_800, &rules);
    let mut options = 0;
    for row in &errors.rows {
        assert_eq!(row.errors[2], row.errors[MOVES]);
        let whole = row.errors[3] - row.errors[KEEPS];
        assert!(whole.abs() < 0.01 * row.errors[KEEPS].max(0.1), "{row:?}");
        options += row.options as usize;
    }
    let (mut counted, mut wide, mut few) = (0, 0, 0);
    let mut missed = Missed::new();
    day.each_pair(1_800, &mut missed, |pair| {
        let contracts = pair.contracts.iter();
        let (every, only_some): (Vec<&Contract>, Vec<&Contract>) =
            contracts.partition(|held| held.reads.are_for_every_rule());
        counted += every.len();
        wide += every.iter().filter(|held| held.distance > 0.03).count();
        few += only_some.len();
    });
    assert_eq!(options, counted);
    let outside = "contract_outside_the_smile";
    let by_the_simple_rules = missed.get(outside).copied().unwrap_or(0);
    assert!(few > 0);
    assert_eq!(errors.missed[outside], by_the_simple_rules + few as u64);
    let beyond = errors
        .rows
        .iter()
        .filter(|r| r.distance == Distance::Beyond);
    assert_eq!(beyond.map(|row| row.options as usize).sum::<usize>(), wide);
    assert!(wide > 0);
    let places: Vec<(Key, Hour, Distance)> = errors
        .rows
        .iter()
        .map(|row| (row.key, row.hour, row.distance))
        .collect();
    let mut once = places.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), places.len());
}

#[test]
fn a_day_tells_how_far_the_options_forward_stood_from_the_index_at_its_first_start_and_its_close() {
    let held = market();
    let mut day = judged(&held, 0);
    let (first, close) = (day.hours.open + 300, day.hours.close);
    let of = |day: &Judged| day_errors(day, 1_800, &[]).gaps;
    let gap = |second: u64| {
        let cut = day.cut(second).unwrap();
        cut.forward - cut.moment.index
    };
    let expected = [Some(gap(first)), Some(gap(close))];
    assert_ne!(expected[0], expected[1]);
    assert_eq!(of(&day), expected);
    let held: Vec<(u64, f64)> = day.minutes.within(0, close - 1).collect();
    day.minutes = Minutes::of_closes(held);
    assert_eq!(of(&day), [expected[0], None]);
}

#[test]
fn a_fast_day_has_one_judged_start_the_one_before_its_largest_hour() {
    let held = market();
    let day = judged(&held, 0);
    let right = Fixed(Shape::Height, 0.0, Some(1.4));
    let errors = day_errors(&day, 300, &[&right]);
    assert!(errors.is_fast(Way::Fall) && !errors.is_fast(Way::Rise));
    assert!(errors.is_faster(Way::Fall));
    let starts: Vec<u64> = errors.fast.iter().map(|fast| fast.start).collect();
    assert!(
        starts
            .iter()
            .all(|start| *start == day.hours.open + 100 * 60)
    );
    let afters: Vec<After> = errors.fast.iter().map(|fast| fast.after).collect();
    assert_eq!(afters, After::ALL);
    let hour = &errors.fast[After::Sixty as usize];
    assert!(hour.options > 5 && hour.far_puts.options > 0 && hour.far_calls.options > 0);
    assert!(hour.errors[2] < 0.5 * hour.errors[MOVES]);
    let puts = &hour.far_puts;
    assert!((puts.predicted[2] / puts.real - 1.0).abs() < 0.05);
    let (mut real, mut options) = (0.0, 0);
    let mut near = (0.0, 0.0, 0);
    day.each_pair(300, &mut Missed::new(), |pair| {
        if pair.start == starts[0] && pair.key.after == After::Sixty {
            for contract in &pair.contracts {
                let far = contract.distance > 0.01 && contract.distance <= 0.03;
                if far && contract.side == Side::Put {
                    real += contract.real;
                    options += 1;
                }
                if contract.distance <= 0.01 {
                    let forward = pair.ahead.strike_at(0.0);
                    let worth = match contract.side {
                        Side::Put => (contract.strike - forward).max(0.0),
                        Side::Call => (forward - contract.strike).max(0.0),
                    };
                    near.0 += contract.real;
                    near.1 += contract.real - worth;
                    near.2 += 1;
                }
            }
        }
    });
    assert_eq!((puts.real, puts.options), (real, options));
    let held = &hour.near;
    assert_eq!((held.real, held.time_value, held.options), near);
    assert!(0.0 < near.1 && near.1 < near.0, "{near:?}");
}

#[test]
fn a_pair_a_rule_has_no_dial_for_is_judged_by_none() {
    let held = market();
    let day = judged(&held, 0);
    let errors = day_errors(&day, 1_800, &[&Fixed(Shape::Blend, 0.0, None)]);
    assert!(errors.rows.is_empty() && errors.fast.is_empty());
    assert!(errors.missed["pair_no_dial"] > 10);
}

#[test]
fn a_start_s_hour_and_a_strike_s_distance_fall_into_the_plan_s_parts() {
    assert_eq!(Hour::of(104 * 60 + 59), Hour::Morning);
    assert_eq!(Hour::of(105 * 60), Hour::Noon);
    assert_eq!(Hour::of(255 * 60), Hour::Noon);
    assert_eq!(Hour::of(256 * 60), Hour::Afternoon);
    let places: Vec<Distance> = [0.0, 0.004_9, 0.005, 0.01, 0.010_1, 0.03, 0.030_1]
        .into_iter()
        .map(Distance::of)
        .collect();
    assert_eq!(
        places,
        [
            Distance::Near,
            Distance::Near,
            Distance::Middle,
            Distance::Middle,
            Distance::Far,
            Distance::Far,
            Distance::Beyond,
        ]
    );
}

#[test]
fn a_volatility_not_above_nothing_is_counted_each_time_a_rule_tells_one() {
    let held = market();
    let day = judged(&held, 2);
    let steep = Fixed(Shape::Slope, 0.0, Some(60.0));
    let errors = day_errors(&day, 1_800, &[&steep]);
    let mut counted = 0;
    day.each_pair(1_800, &mut Missed::new(), |pair| {
        let every = pair.contracts.iter();
        let every = every.filter(|held| held.reads.are_for_every_rule());
        let sigma = |held: &Contract| held.reads.sigma(Shape::Slope.rule(60.0));
        let nothing = every.filter(|held| sigma(held).is_some_and(|sigma| sigma <= 0.0));
        counted += nothing.count() as u64;
    });
    assert!(counted > 0);
    assert_eq!(errors.missed["price_no_volatility"], counted);
}
