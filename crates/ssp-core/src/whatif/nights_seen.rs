use crate::whatif::days::Day;
use crate::whatif::errors::Dialled;
use crate::whatif::judge::Timed;
use crate::whatif::judging::{Start, dice_of};
use crate::whatif::luck::{Stands, bell_miss, miss};
use crate::whatif::night_heights::{HeightNight, HeightSeen, RealHeights};
use crate::whatif::past_day::NightKind;
use crate::whatif::paths::night_smiles::NightSmiles;
use crate::whatif::paths::over_night::{
    DayOn, NightForm, NightThen, Nights, OPENS, Tomorrow, nights_before, over_night, usual_nights,
};
use crate::whatif::paths::{Dice, Paths, paths};
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::{Hours, MINUTE};
use crate::whatif::walk::Walk;
use time::Date;

pub const FORMS: usize = NightForm::ALL.len();
pub const SEEDS: [u64; 5] = [1, 2, 3, 4, 5];
pub const ENDS: [(&str, Option<usize>); 3] =
    [("09:20", Some(OPENS)), ("09:45", Some(30)), ("close", None)];
pub const RIVALS: [&str; 2] = ["a_bell_at_india_vix_and_the_clock", "past_days_unscaled"];
const PERCENT: f64 = 100.0;
const HUNDREDTHS: f64 = 10_000.0;
const TRADING_DAYS: f64 = 250.0;
const STEADY: usize = 15;
const STEADY_AT: usize = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct FormSeen {
    pub night: Stands,
    pub ends: [Stands; ENDS.len()],
    pub misses: [f64; ENDS.len()],
}

#[derive(Debug, Clone, PartialEq)]
pub struct NightSeen {
    pub date: Date,
    pub days_left: usize,
    pub kind: NightKind,
    pub lent_by: NightKind,
    pub past_nights: usize,
    pub real: f64,
    pub largest: Option<f64>,
    pub vix_off: Option<f64>,
    pub rivals: [[f64; RIVALS.len()]; ENDS.len()],
    pub seen: Vec<[FormSeen; FORMS]>,
    pub heights: Result<HeightSeen, &'static str>,
}

struct Real {
    night: f64,
    evening_vix: f64,
    ends: [f64; ENDS.len()],
    went_on: f64,
    minutes: [usize; ENDS.len()],
    vix: Option<f64>,
}

fn real<D: PlayedDay>(start: &Start<'_, D>, next: Date) -> Result<(Real, Hours), &'static str> {
    let (known, table) = (start.known, start.read.table());
    let around = start.read.around();
    let hours = Hours::of(around.sessions, around.index, next).ok_or("no_hours")?;
    let last = |hours: Hours| ((hours.close - hours.open) / MINUTE) as usize;
    let evening = table.day(known.date()).ok_or("today_not_held")?;
    let morning = table.day(next).ok_or("next_day_not_held")?;
    let evening_vix = evening.last_vix_x100().ok_or("no_vix_in_the_evening")? / HUNDREDTHS;
    let evening = Walk::then(&evening, None, Some(last(known.hours())));
    let morning = Walk::then(&morning, None, Some(last(hours)));
    let minutes = ENDS.map(|(_, minutes)| minutes.unwrap_or(last(hours)));
    let whole =
        evening.last() == last(known.hours()) && evening.holds(evening.last(), evening.last());
    if !whole || minutes.iter().any(|at| !morning.holds(*at, *at)) {
        return Err("a_minute_is_missing");
    }
    let began = f64::from(start.paths.spots().path(0)[0]).ln();
    Ok((
        Real {
            evening_vix,
            night: morning.logs()[OPENS] - evening.logs()[evening.last()],
            ends: minutes.map(|at| morning.logs()[at] - began),
            went_on: morning.logs()[STEADY_AT] - morning.logs()[OPENS],
            minutes,
            vix: morning.vix(STEADY),
        },
        hours,
    ))
}

fn far_out(paths: &Paths, moves: &mut [f64]) {
    for (path, moved) in moves.iter_mut().enumerate() {
        if moved.is_nan() {
            let line = paths.spots().path(path);
            let known = line.iter().rfind(|level| !level.is_nan());
            let fell = known.is_some_and(|level| *level < line[0]);
            *moved = if fell {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
    }
}

fn form_seen(paths: &Paths, on: &DayOn, real: &Real, usual: [f64; ENDS.len()]) -> FormSeen {
    let mut night = on.night.clone();
    far_out(paths, &mut night);
    let start = f64::from(paths.spots().path(0)[0]).ln();
    let mut misses = [f64::NAN; ENDS.len()];
    let ends = std::array::from_fn(|end| {
        let levels = on.lines.spot(real.minutes[end] - OPENS);
        let mut moves: Vec<f64> = levels
            .iter()
            .map(|level| f64::from(*level).ln() - start)
            .collect();
        let mut held: Vec<f64> = moves
            .iter()
            .copied()
            .filter(|moved| !moved.is_nan())
            .collect();
        misses[end] = miss(&mut held, real.ends[end]) / usual[end];
        far_out(paths, &mut moves);
        Stands::among(moves.into_iter(), real.ends[end])
    });
    FormSeen {
        night: Stands::among(night.into_iter(), real.night),
        ends,
        misses,
    }
}

fn rivals(
    start: &Start<'_, impl Sized>,
    nights: &[NightThen],
    (real, usual): (&Real, [f64; ENDS.len()]),
) -> [[f64; RIVALS.len()]; ENDS.len()] {
    let from = start.paths.from;
    std::array::from_fn(|end| {
        let then = nights.iter().filter_map(|night| {
            let [evening, morning] = start.behind.days_of(night)?;
            let at = real.minutes[end];
            let held = evening.holds(from, from) && morning.holds(at, at);
            held.then(|| morning.logs()[at] - evening.logs()[from])
        });
        let (real, usual) = (real.ends[end], usual[end]);
        let mut then: Vec<f64> = then.collect();
        [
            bell_miss(usual, real) / usual,
            miss(&mut then, real) / usual,
        ]
    })
}

pub fn night_seen<D: PlayedDay>(
    start: &Start<'_, D>,
    dice: Dice,
) -> Option<Result<NightSeen, &'static str>> {
    let today = start.known.day();
    (today.days_left > 0).then(|| seen(start, today, dice))
}

fn seen<D: PlayedDay>(
    start: &Start<'_, D>,
    today: Day,
    dice: Dice,
) -> Result<NightSeen, &'static str> {
    let (known, behind, dialled) = (start.known, start.behind, start.dialled);
    let around = start.read.around();
    let next = around.trading.after(today.date).ok_or("no_next_day")?;
    let (real, hours) = real(start, next)?;
    let day = Day {
        date: next,
        expiry: today.expiry,
        days_left: today.days_left - 1,
    };
    let timed = Timed::as_known_on(today.date, day, &around).map_err(|why| why.name())?;
    let table = (start.read.table(), &around);
    let on = behind.tomorrow((day, &timed), table, start.read.week());
    let on = on.map_err(|why| why.name())?;
    let least = dice.least_past_days;
    let on = Tomorrow::of(on, known, dialled as &dyn Dialled, least).map_err(|why| why.name())?;
    let (all, kind) = (nights_before(behind), NightKind::between(today.date, next));
    let vix = known.india_vix().ok_or("no_vix")? / PERCENT;
    let nights = Nights::of(&all, kind, vix, least).ok_or("no_past_night")?;
    let clock = &start.read.timed().clock;
    let usual = real.minutes.map(|minute| {
        let share = clock.between(known.second(), hours.open + minute as u64 * MINUTE);
        vix * (share / TRADING_DAYS).sqrt()
    });
    let height = || {
        let moved = [real.night, real.night + real.went_on];
        let real = RealHeights::of(start, next, (&on, real.evening_vix, moved))?;
        Ok(HeightNight {
            smiles: NightSmiles::of([behind, &on.behind], &all, (vix, least), dialled)?,
            real,
            usual: usual_nights(&all)[kind as usize],
            tilt: known.cut().tilt,
        })
    };
    let height = height();
    let mut heights = Vec::with_capacity(SEEDS.len());
    let mut vix_off = None;
    let mut found: Vec<[FormSeen; FORMS]> = Vec::with_capacity(SEEDS.len());
    for seed in SEEDS {
        let dice = dice_of(Dice { seed, ..dice }, today.date);
        let drawn = paths(known, behind, dialled, dice).map_err(|why| why.name())?;
        found.push(NightForm::ALL.map(|form| {
            let around = (known, behind, &drawn);
            let tomorrow = &on;
            let on = over_night(around, (tomorrow, &nights), (form, dice.seed));
            if let (NightForm::Like, Ok(height)) = (form, &height) {
                heights.push(height.seen((&drawn, &on, tomorrow), dice.seed));
            }
            let middle = middle_of(&on.vix).zip(real.vix);
            vix_off = vix_off.or(middle.map(|(middle, real)| (middle / real).ln()));
            form_seen(&drawn, &on, &real, usual)
        }));
    }
    Ok(NightSeen {
        date: today.date,
        days_left: today.days_left,
        kind,
        lent_by: nights.lent_by,
        past_nights: nights.nights.len(),
        real: real.night / real.evening_vix,
        largest: nights.largest,
        vix_off,
        rivals: rivals(start, &all, (&real, usual)),
        seen: found,
        heights: height.map(|height| height.told(heights)),
    })
}

fn middle_of(values: &[f64]) -> Option<f64> {
    let mut values: Vec<f64> = values
        .iter()
        .copied()
        .filter(|value| !value.is_nan())
        .collect();
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/nights_seen.rs"]
pub(crate) mod tests;
