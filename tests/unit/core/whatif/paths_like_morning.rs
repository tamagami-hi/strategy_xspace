use super::tests::DICE;
use super::*;
use crate::whatif::behind::morning::tests::{a_market_whose_expiry_mornings_are_lively, today_of};
use crate::whatif::behind::tests::{MadeDay, RULE, World};
use crate::whatif::behind::{Behind, Form};
use crate::whatif::judging::{WHOLE, WITH_A_LIKE_MORNING};

const FROM: usize = 60;
const MANY: Dice = Dice {
    paths: 2_000,
    ..DICE
};

fn at(world: &World, at: usize, form: Form) -> (Behind, Paths) {
    let today = today_of(1);
    let behind = world.behind(today.day, form);
    let paths = paths(&world.known(&today, at), &behind, &RULE, MANY).unwrap();
    (behind, paths)
}

fn shares(world: &World, from: usize, form: Form) -> Vec<Vec<f64>> {
    let today = today_of(1);
    let known = world.known(&today, from);
    let behind = world.behind(today.day, form);
    let vix = known.india_vix().unwrap() / PERCENT;
    let morning = behind.like_this_morning(&super::today(&known), known.evening().index, vix);
    let stands = Stands {
        from,
        sized_at: None,
        vix,
        evening: known.evening().vix,
        morning: morning.as_deref(),
    };
    let ready = |run: Run| Ready::of(&behind, &RULE, stands, (run, 1)).unwrap();
    let shares = |ready: Ready| {
        let [index, smile] =
            [&ready.index, ready.whose_smile()].map(|days| days.weights().to_vec());
        [index, smile].concat()
    };
    let runs = behind.runs(from).into_iter();
    runs.map(|run| shares(ready(run))).collect()
}

#[test]
fn every_run_weighs_the_index_s_days_by_the_morning_and_the_smile_s_days_as_before() {
    let world = a_market_whose_expiry_mornings_are_lively();
    let today = today_of(1);
    let behind = world.behind(today.day, WITH_A_LIKE_MORNING);
    let known = world.known(&today, FROM);
    let vix = known.india_vix().unwrap() / PERCENT;
    let like = behind.like_this_morning(&super::today(&known), known.evening().index, vix);
    let like = like.unwrap();
    let (plain, asked) = (
        shares(&world, FROM, WHOLE),
        shares(&world, FROM, WITH_A_LIKE_MORNING),
    );
    assert_eq!((plain.len(), asked.len()), (4, 4));
    for (plain, asked) in plain.iter().zip(&asked) {
        let days = like.len();
        assert_eq!(plain[days..], asked[days..]);
        let by_hand: Vec<f64> = plain[..days]
            .iter()
            .zip(&like)
            .map(|(a, b)| a * b)
            .collect();
        let most = by_hand.iter().copied().fold(0.0, f64::max);
        for (asked, by_hand) in asked[..days].iter().zip(&by_hand) {
            assert!((asked - by_hand / most).abs() < 1e-12, "{asked} {by_hand}");
        }
    }
}

#[test]
fn the_paths_come_from_days_that_began_alike_and_their_smiles_stay_the_same() {
    let world = a_market_whose_expiry_mornings_are_lively();
    let ((_, plain), (behind, asked)) = (
        at(&world, FROM, WHOLE),
        at(&world, FROM, WITH_A_LIKE_MORNING),
    );
    let known = world.known(&today_of(1), FROM);
    let vix = known.india_vix().unwrap() / PERCENT;
    let like = behind.like_this_morning(&today(&known), known.evening().index, vix);
    let like = like.unwrap();
    let mean = |drawn: &Paths| {
        let of = drawn.runs[0].taken.iter().map(|day| like[*day as usize]);
        of.sum::<f64>() / drawn.count as f64
    };
    assert!(
        mean(&asked) > mean(&plain) + 0.1,
        "{} {}",
        mean(&asked),
        mean(&plain)
    );
    for (plain, asked) in plain.runs.iter().zip(&asked.runs) {
        assert_eq!(plain.smiles, asked.smiles);
    }
    let days = asked.runs[0].different_days();
    assert!(days > 40.0, "{days}");
}

#[test]
fn a_minute_later_most_paths_keep_their_day() {
    let world = a_market_whose_expiry_mornings_are_lively();
    let keep = |from: usize, form: Form| {
        let ((_, one), (_, other)) = (at(&world, from, form), at(&world, from + 1, form));
        let same = one.runs[0].taken.iter().zip(&other.runs[0].taken);
        same.filter(|(one, other)| one == other).count() as f64 / MANY.paths as f64
    };
    let kept = [5, 14, 20, 30, 60, 200].map(|from| keep(from, WITH_A_LIKE_MORNING));
    assert!(kept.iter().all(|kept| *kept > 0.8), "{kept:?}");
}

#[test]
fn a_morning_like_few_before_it_is_drawn_as_a_whole_day_and_says_so() {
    let world = a_market_whose_expiry_mornings_are_lively();
    let least = Dice {
        least_past_days: 30,
        ..DICE
    };
    let mut wild = today_of(1);
    let mut stood = wild.logs[0];
    for (at, log) in wild.logs.iter_mut().enumerate() {
        *log = stood;
        stood += if at % 2 == 0 { 0.004 } else { -0.004 };
    }
    let of = |today: &MadeDay, form: Form| {
        let (behind, known) = (world.behind(today.day, form), world.known(today, FROM));
        let drawn = paths(&known, &behind, &RULE, least).unwrap();
        let each = each_day((&known, &behind, &RULE), &drawn).unwrap();
        (drawn, each.weights)
    };
    let ((plain, days), (asked, asked_days)) = (of(&wild, WHOLE), of(&wild, WITH_A_LIKE_MORNING));
    assert!(asked.few_began_alike && !plain.few_began_alike);
    assert_eq!(asked.runs, plain.runs);
    let bits =
        |drawn: &Paths| -> Vec<u32> { drawn.spot(200).iter().map(|spot| spot.to_bits()).collect() };
    assert_eq!(bits(&asked), bits(&plain));
    assert_eq!(days, asked_days);
    let (usual, usual_days) = of(&today_of(1), WITH_A_LIKE_MORNING);
    assert!(!usual.few_began_alike && usual.runs[0].days >= 30);
    assert_ne!(usual_days, of(&today_of(1), WHOLE).1);
    let refused = Dice {
        least_past_days: 1_000,
        ..DICE
    };
    let behind = world.behind(wild.day, WITH_A_LIKE_MORNING);
    let refused = paths(&world.known(&wild, FROM), &behind, &RULE, refused);
    assert_eq!(
        refused.unwrap_err(),
        NotKnown::FewPastDays(plain.runs[0].days)
    );
}
