use super::*;
use crate::whatif::behind::tests::World;
use crate::whatif::nights_seen::tests::{DICE, played};
use crate::whatif::nights_seen::{NightSeen, SEEDS};
use crate::whatif::paths::night_smiles::tests::whose_heights_answer;
use crate::whatif::paths::over_night::tests::{TODAY, a_market};

const FIRST: usize = HeightForm::AsByDay as usize;

fn seen(world: World) -> Result<HeightSeen, &'static str> {
    let night: NightSeen = played(world).unwrap().unwrap();
    night.heights
}

fn answers_much(moved: NightMoved) -> f64 {
    [0.3, -0.3][usize::from(moved.by >= 0.0)]
}

#[test]
fn a_real_change_stands_among_the_paths_whose_index_went_the_same_way() {
    let world = whose_heights_answer(|_, moved| answers_much(moved));
    let [evening, morning] = [TODAY, TODAY + 1].map(|day| &world.days[day]);
    let moved = [OPENS, 30].map(|at| morning.logs[at] - evening.logs[375]);
    let left = morning.heights[OPENS] / evening.heights[375];
    let seen = seen(world).unwrap();
    assert_eq!(seen.ways, moved.map(|moved| Way::of(0.0, moved)));
    assert!(
        (seen.changed[0] - left.ln()).abs() < 1e-3,
        "{:?}",
        seen.changed
    );
    assert_eq!(seen.seen.len(), SEEDS.len());
    let like = HeightForm::OfALikeNight as usize;
    for draw in &seen.seen {
        for form in draw.iter().flatten() {
            for stands in form.stands {
                assert!(stands.of > 20 && stands.of < DICE.paths, "{stands:?}");
            }
            assert!(form.miss > 0.0);
        }
        let stands = draw[like].unwrap().stands[0];
        assert!(stands.is_within(20), "{stands:?}");
        assert!(draw[like].unwrap().miss < draw[FIRST].unwrap().miss);
    }
}

#[test]
fn without_nights_of_a_year_before_only_the_rule_as_by_day_is_asked() {
    let seen = seen(a_market(|at, _| 0.002 * [1.0, -1.0][at / 2 % 2])).unwrap();
    assert_eq!(seen.answers, None);
    for draw in &seen.seen {
        let held = draw.map(|form| form.is_some());
        assert_eq!(held, [true, false, false]);
    }
}

#[test]
fn a_night_without_a_smile_at_either_end_is_left_out_by_name() {
    let without = |day: usize, minute: usize| {
        let mut world = whose_heights_answer(|_, _| 0.0);
        world.days[day].unread = vec![minute];
        seen(world).map(|_| ())
    };
    assert_eq!(without(TODAY, 375), Err("no_smile_in_the_evening"));
    for minute in [OPENS, 30] {
        let found = without(TODAY + 1, minute);
        assert_eq!(found, Err("no_smile_in_the_morning"));
    }
}
