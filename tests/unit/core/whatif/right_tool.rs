use super::*;
use crate::whatif::judging::WHOLE as WHOLE_DAY;
use crate::whatif::judging::tests::asked;
use crate::whatif::paths::Paths;
use crate::whatif::paths::tests::DICE;
use crate::whatif::price::tests::play;
use crate::whatif::seen::day_seen;

fn told(days_left: usize) -> (RightToolSeen, Paths, Vec<Seen>, f64) {
    let play = play(days_left);
    let mut found = asked((&play, &play.today), WHOLE_DAY, &[30], |start| {
        let other = Dice {
            seed: DICE.seed ^ THE_TRUTH_S_DICE,
            paths: TRUTHS,
            ..DICE
        };
        let other = dice_of(other, start.known.date());
        let truths = paths(start.known, start.behind, start.dialled, other).unwrap();
        let by_hand = (0..TRUTHS).map(|path| {
            let way = RealWay::along(truths.spots().path(path));
            let start = Start {
                way: &way,
                ..*start
            };
            day_seen(&start).unwrap()
        });
        let by_hand = by_hand.collect();
        let strike = crate::whatif::picture::at_the_money(start.known).unwrap();
        (
            right_tool_seen(start, DICE).unwrap(),
            truths,
            by_hand,
            strike,
        )
    });
    found.remove(0).found.unwrap()
}

#[test]
fn a_truth_is_judged_as_a_real_day_that_went_its_way() {
    let (told, _, by_hand, _) = told(1);
    assert_eq!(told.by_its_own.len(), TRUTHS);
    for hand in &by_hand {
        let is_it = |truth: &&Truth| truth.seen.half_hours == hand.half_hours;
        let seen = &told.by_its_own.iter().find(is_it).unwrap().seen;
        let ends = |seen: &Seen| seen.ends.map(|end| end.map(|end| (end.miss, end.rivals)));
        assert_eq!(ends(seen), ends(hand));
        assert_eq!((seen.third, seen.turned), (hand.third, hand.turned));
        for (one, other) in seen.whole.iter().zip(&hand.whole) {
            assert_eq!((one.alike, one.of), (0, other.of));
            assert!((other.under..=other.under + other.alike).contains(&one.under));
        }
    }
    let sizes = told.by_its_own.iter();
    let sizes: Vec<usize> = sizes
        .map(|truth| truth.seen.whole[ITS_SIZE].under)
        .collect();
    assert!(sizes.is_sorted() && sizes[0] < sizes[TRUTHS - 1]);
    let outside = sizes.iter().filter(|under| {
        let share = **under as f64 / told.by_its_own[0].seen.whole[ITS_SIZE].of as f64;
        !(0.1..=0.9).contains(&share)
    });
    assert!((8..=34).contains(&outside.count()), "{sizes:?}");
}

#[test]
fn on_an_expiry_day_a_truth_s_straddle_closes_at_its_settlement() {
    let (told, truths, _, strike) = told(0);
    let last_half = truths.minutes() - 30..truths.minutes();
    let settled = |path: usize| {
        let levels = last_half.clone().map(|at| f64::from(truths.spot(at)[path]));
        levels.sum::<f64>() / 30.0
    };
    let mut by_hand: Vec<f64> = (0..TRUTHS)
        .map(|path| ((settled(path) - strike).abs() * 20.0).round().max(1.0))
        .collect();
    let priced = told.by_its_own.iter().map(|truth| truth.priced.as_ref());
    let mut found: Vec<f64> = priced
        .map(|priced| priced.unwrap().ticks[0][1].unwrap().real)
        .collect();
    by_hand.sort_by(f64::total_cmp);
    found.sort_by(f64::total_cmp);
    for (found, by_hand) in found.iter().zip(&by_hand) {
        assert!((found - by_hand).abs() <= 1.0, "{found} for {by_hand}");
    }
}

#[test]
fn a_law_keeps_one_size_all_day_or_lets_it_fade_by_half_in_an_hour() {
    let sizes = [0.001; 360];
    let told = LAWS.map(|law| {
        let mut dice = SplitMix64::new(11);
        let halves = |logs: &[f64]| {
            [&logs[..=180], &logs[180..]].map(|half| {
                let steps = half.windows(2).map(|two| (two[1] - two[0]).powi(2));
                (steps.sum::<f64>() / 180.0).sqrt().ln() - 0.001_f64.ln()
            })
        };
        let days: Vec<[f64; 2]> = (0..2_000)
            .map(|_| halves(&a_day_by(law, &sizes, &mut dice)))
            .collect();
        let usual = days.iter().map(|day| (2.0 * day[0]).exp()).sum::<f64>() / 2_000.0;
        assert!((usual.sqrt() - 1.0).abs() < 0.03, "{usual}");
        let size = |of: &dyn Fn(&[f64; 2]) -> f64| {
            let squares = days.iter().map(|day| of(day).powi(2));
            (squares.sum::<f64>() / days.len() as f64).sqrt()
        };
        [size(&|day| day[0]), size(&|day| day[1] - day[0])]
    });
    let [[one_size, one_apart], [fades, fades_apart]] = told;
    assert!((one_size - 0.35).abs() < 0.03, "{one_size}");
    assert!(one_apart < 0.1, "{one_apart}");
    assert!((0.2..0.4).contains(&fades), "{fades}");
    assert!(fades_apart > 0.25, "{fades_apart}");
}
