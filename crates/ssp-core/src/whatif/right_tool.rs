use crate::sweep::seeded::SplitMix64;
use crate::whatif::cooling::{CooledSeen, cooled_against};
use crate::whatif::judging::{Start, dice_of};
use crate::whatif::luck::Stands;
use crate::whatif::paths::{Dice, paths, today};
use crate::whatif::played::PlayedDay;
use crate::whatif::priced_seen::{PricedSeen, priced_against, priced_seen};
use crate::whatif::real_way::RealWay;
use crate::whatif::seen::{Drawn, Seen};
use crate::whatif::ways::WHOLE;
use std::f64::consts::TAU;
use time::Date;

pub const TRUTHS: usize = 100;
pub const ITS_SIZE: usize = WHOLE.len() - 1;
pub const LAWS: [Law; 2] = [
    Law {
        name: "one_size_all_day",
        of_the_day: 0.35,
        now: 0.0,
    },
    Law {
        name: "a_size_that_fades",
        of_the_day: 0.15,
        now: 0.35,
    },
];
const THE_TRUTH_S_DICE: u64 = 0x0D1C_E0FA_7284;
const FADES_BY_HALF_IN: f64 = 60.0;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Law {
    pub name: &'static str,
    of_the_day: f64,
    now: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Truth {
    pub seen: Seen,
    pub priced: Option<PricedSeen>,
    pub cooled: Option<CooledSeen>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RightToolSeen {
    pub date: Date,
    pub real_size: Stands,
    pub by_its_own: Vec<Truth>,
    pub by_a_law: [Vec<Seen>; LAWS.len()],
}

pub fn bell(dice: &mut SplitMix64) -> f64 {
    let mut share = || (dice.next_u64() >> 11) as f64 / (1_u64 << 53) as f64;
    let (one, two) = (1.0 - share(), share());
    (-2.0 * one.ln()).sqrt() * (TAU * two).cos()
}

pub fn a_day_by(law: Law, sizes: &[f64], dice: &mut SplitMix64) -> Vec<f64> {
    let kept = 0.5_f64.powf(1.0 / FADES_BY_HALF_IN);
    let fresh = law.now * (1.0 - kept * kept).sqrt();
    let (of_the_day, mut now) = (law.of_the_day * bell(dice), law.now * bell(dice));
    let even = law.of_the_day.powi(2) + law.now.powi(2);
    let mut logs = vec![0.0];
    let mut log = 0.0;
    for size in sizes {
        now = kept * now + fresh * bell(dice);
        log += size * (of_the_day + now - even).exp() * bell(dice);
        logs.push(log);
    }
    logs
}

fn untied(mut seen: Seen, dice: &mut SplitMix64) -> Seen {
    for stands in &mut seen.whole {
        *stands = stands.untied(dice);
    }
    for end in seen.ends.iter_mut().flatten() {
        end.stands = end.stands.untied(dice);
    }
    seen
}

pub fn right_tool_seen<D: PlayedDay>(start: &Start<'_, D>, dice: Dice) -> Option<RightToolSeen> {
    let (known, behind, date) = (start.known, start.behind, start.known.date());
    let other = Dice {
        seed: dice.seed ^ THE_TRUTH_S_DICE,
        paths: TRUTHS,
        ..dice
    };
    let other = dice_of(other, date);
    let truths = paths(known, behind, start.dialled, other).ok()?;
    let drawn = Drawn::of(known, behind, start.paths)?;
    let third = start.third();
    let beside = |levels: Vec<f32>| Seen {
        third,
        ..drawn.beside(&RealWay::along(levels))
    };
    let real = priced_seen(start).and_then(Result::ok);
    let mut priced = real
        .and_then(|real| Some((real, priced_against(start, &truths).ok()?)))
        .map(|(real, truths)| {
            let truths = truths.into_iter();
            truths.map(move |truth| truth.where_read(&real))
        });
    let mut cooled = cooled_against(start, &truths).map(Vec::into_iter);
    let spots = truths.spots();
    let mut ties = SplitMix64::new(other.seed);
    let truth = |path: usize| Truth {
        seen: untied(beside(spots.path(path)), &mut ties),
        priced: priced.as_mut().and_then(Iterator::next),
        cooled: cooled.as_mut().and_then(Iterator::next),
    };
    let mut by_its_own: Vec<Truth> = (0..TRUTHS).map(truth).collect();
    by_its_own.sort_by_key(|truth| truth.seen.whole[ITS_SIZE].under);
    let so_far = today(known);
    let (from, vix) = (so_far.last(), known.india_vix()? / PERCENT);
    let size = behind.size(so_far.logs(), from, vix);
    let sizes: Vec<f64> = (from..behind.close())
        .map(|minute| behind.usual(size, (minute, minute + 1)))
        .collect();
    let level = f64::from(truths.spot(0)[0]);
    let mut dice = SplitMix64::new(other.seed);
    let by_a_law = LAWS.map(|law| {
        let day = |_: usize| {
            let logs = a_day_by(law, &sizes, &mut dice);
            beside(logs.iter().map(|log| (level * log.exp()) as f32).collect())
        };
        (0..TRUTHS).map(day).collect()
    });
    Some(RightToolSeen {
        date,
        real_size: drawn.beside(start.way).whole[ITS_SIZE],
        by_its_own,
        by_a_law,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/right_tool.rs"]
mod tests;
