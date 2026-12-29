use super::*;
use crate::whatif::given::reach;
use crate::whatif::given::tests::{FROM, held};

fn sorted(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    values
}

fn near(one: f32, other: f64) -> bool {
    (f64::from(one) / other - 1.0).abs() < 1e-6
}

#[test]
fn the_hour_begins_at_the_index_of_now_and_ends_where_the_tested_answers_end() {
    let held = held(0.8);
    let around = (&held.known, &held.behind);
    let asked = (&held.mover, Some(&held.learnt));
    let usual = reach(around, FROM, asked).unwrap().usual;
    let now = f64::from(held.paths.spot(0)[0]);
    let mut middles = Vec::new();
    for hours in [-3.0, 3.0] {
        let moved = hours * usual;
        let found = given(around, &held.paths, asked, moved).unwrap();
        let told = hour_asked(around, &held.paths, asked, moved).unwrap();
        let ends = found.ends.iter().zip(&found.by);
        let ends = sorted(ends.map(|(ends, by)| now * (ends + by).exp()));
        let outside = ends.len() / 20;
        assert!(outside > 0);
        assert_eq!(
            (told.paths, told.levels.middle.len()),
            (ends.len(), HOUR + 1)
        );
        let [[p5, p95], [p25, p75]] = &told.levels.inner;
        for line in [p5, p25, &told.levels.middle, p75, p95] {
            assert!(near(line[0], now), "{}", line[0]);
        }
        assert!(near(p5[HOUR], ends[outside - 1]));
        assert!(near(p95[HOUR], ends[ends.len() - outside]));
        let after = found.ends.iter().map(|ends| now * ends.exp());
        let after = sorted(after);
        assert!(near(told.without.inner[0][0][0], after[outside - 1]));
        assert_eq!(told.own_weight, found.own_weight);
        assert!((told.usual_hours - hours).abs() < 1e-9);
        middles.push(told.levels.middle[HOUR]);
    }
    assert!(
        middles[0] < now as f32 && middles[1] > now as f32,
        "{middles:?}"
    );
}

#[test]
fn a_question_that_is_refused_has_no_lines() {
    let held = held(0.8);
    let around = (&held.known, &held.behind);
    let asked = (&held.mover, Some(&held.learnt));
    let far = 1.01 * reach(around, FROM, asked).unwrap().furthest;
    let refused = hour_asked(around, &held.paths, asked, far);
    assert_eq!(refused, Err(Refused::BeyondTested));
}
