use crate::whatif::alike::{COUNTS_FROM, weight};
use crate::whatif::along::Told;
use crate::whatif::behind::Behind;
use crate::whatif::dice::{Weights, day_of, like_day_of};
use crate::whatif::errors::Dialled;
use crate::whatif::form::{Group, Way};
use crate::whatif::like::moves_apart;
use crate::whatif::paths::over_night::{NightThen, OPENS, usual_nights};
use crate::whatif::price::LONGEST;
use crate::whatif::then::Then;

const A_NIGHT_S_SMILE_DICE: usize = 30_000;
const PERCENT: f64 = 100.0;
const LEAST_FOR_AN_ANSWER: usize = 10;
pub const FEW_NIGHTS: &str = "few_past_nights_with_a_smile";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightForm {
    AsByDay,
    OfTheNight,
    OfALikeNight,
}

impl HeightForm {
    pub const ALL: [Self; 3] = [Self::AsByDay, Self::OfTheNight, Self::OfALikeNight];

    pub fn name(self) -> &'static str {
        match self {
            Self::AsByDay => "height_as_by_day",
            Self::OfTheNight => "height_of_the_night",
            Self::OfALikeNight => "height_of_a_like_night",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Evening {
    pub height: f64,
    pub tilt: f64,
    pub vix: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightMoved {
    pub by: f64,
    pub usual: f64,
}

type Answers = [f64; Way::ALL.len()];

#[derive(Debug, Clone, Copy)]
struct SmileThen {
    year: i32,
    evening: Evening,
    moved: NightMoved,
    left: (f64, f64),
    changed: f64,
}

pub struct NightSmiles<'a> {
    dialled: &'a dyn Dialled,
    group: Group,
    left: (f64, f64),
    pub answers: Option<Answers>,
    pub nights: usize,
    moves: Vec<f64>,
    own: [Vec<f64>; HeightForm::ALL.len()],
    weights: Weights,
}

fn lender(behind: &Behind, walk: usize) -> Option<&Then> {
    let alike = behind.alike();
    let at = alike.binary_search_by_key(&walk, |then| then.walk).ok()?;
    Some(&alike[at])
}

fn smiles([today, next]: [&Behind; 2], all: &[NightThen]) -> Vec<SmileThen> {
    let usual = usual_nights(all);
    let of = |night: &NightThen| {
        let evening = lender(today, night.next.checked_sub(1)?)?;
        let morning = lender(next, night.next)?;
        let last = today.walk(evening).last();
        let (height, tilt) = evening.stood(last)?;
        let usual = usual[night.kind as usize] * night.vix;
        Some(SmileThen {
            year: night.evening.year(),
            evening: Evening {
                height,
                tilt,
                vix: night.vix,
            },
            moved: NightMoved {
                by: night.moved,
                usual: night.moved / usual,
            },
            left: (evening.left[last], morning.left[OPENS]),
            changed: (morning.height(OPENS)? / height).ln(),
        })
    };
    all.iter().filter_map(of).collect()
}

fn told(
    (dialled, group): (&dyn Dialled, Group),
    (evening, moved): (Evening, NightMoved),
    left: (f64, f64),
    answers: Option<Answers>,
) -> Option<f64> {
    let way = Way::of(0.0, moved.by);
    let place = (group, way);
    let told = Told::after(LONGEST, dialled, place, PERCENT * evening.vix, left)?;
    let by = if answers.is_some() { 0.0 } else { moved.by };
    let height = told.height(evening.height, evening.tilt, by) / evening.height;
    let answer = answers.map_or(0.0, |answers| answers[way as usize] * moved.usual.abs());
    Some(height.ln() + answer).filter(|told| told.is_finite())
}

fn answers(rule: (&dyn Dialled, Group), smiles: &[SmileThen], year: i32) -> Option<Answers> {
    let before = smiles.iter().filter(|then| then.year < year);
    let read = before.filter_map(|then| {
        let still = told(rule, (then.evening, then.moved), then.left, Some([0.0; 2]))?;
        Some((then.moved, then.changed - still))
    });
    let read: Vec<(NightMoved, f64)> = read.collect();
    let [fall, rise] = Way::ALL.map(|way| {
        let its = read
            .iter()
            .filter(|(moved, _)| Way::of(0.0, moved.by) == way);
        let its: Vec<(f64, f64)> = its
            .map(|(moved, left)| (moved.usual.abs(), *left))
            .collect();
        let sum = |of: fn(&(f64, f64)) -> f64| its.iter().map(of).sum::<f64>();
        let answer = sum(|(moved, left)| moved * left) / sum(|(moved, _)| moved * moved);
        (its.len() >= LEAST_FOR_AN_ANSWER && answer.is_finite()).then_some(answer)
    });
    Some([fall?, rise?])
}

impl<'a> NightSmiles<'a> {
    pub fn of(
        [today, next]: [&Behind; 2],
        all: &[NightThen],
        (vix, least): (f64, usize),
        dialled: &'a dyn Dialled,
    ) -> Result<Self, &'static str> {
        let (group, smiles) = (today.group(today.close()), smiles([today, next], all));
        let rule = (dialled, group);
        let answers = answers(rule, &smiles, today.day().date.year());
        let own = HeightForm::ALL.map(|form| {
            let own = smiles.iter().map(|then| {
                let answers = match form {
                    HeightForm::AsByDay => None,
                    _ => Some(answers?),
                };
                let night = (then.evening, then.moved);
                Some(then.changed - told(rule, night, then.left, answers)?)
            });
            own.map(|own| own.unwrap_or(f64::NAN)).collect()
        });
        let weights: Vec<f64> = smiles
            .iter()
            .map(|then| weight(vix, then.evening.vix))
            .collect();
        let counts = weights.iter().filter(|weight| **weight >= COUNTS_FROM);
        let nights = counts.count();
        if nights < least {
            return Err(FEW_NIGHTS);
        }
        Ok(Self {
            dialled,
            group,
            left: (today.left(today.close()), next.left(OPENS)),
            answers,
            nights,
            moves: smiles.iter().map(|then| then.moved.usual).collect(),
            own,
            weights: Weights::of(&weights).ok_or(FEW_NIGHTS)?,
        })
    }

    pub fn lent_by(&self, form: HeightForm, (seed, path): (u64, u32), moved: NightMoved) -> usize {
        let place = A_NIGHT_S_SMILE_DICE;
        match form {
            HeightForm::AsByDay | HeightForm::OfTheNight => {
                day_of(seed, path, place, &self.weights)
            }
            HeightForm::OfALikeNight => {
                let apart = |night: usize| moves_apart(moved.usual, self.moves[night]);
                like_day_of((seed, path, place), &self.weights, apart)
            }
        }
    }

    pub fn changed(
        &self,
        form: HeightForm,
        dice: (u64, u32),
        (evening, moved): (Evening, NightMoved),
    ) -> Option<f64> {
        let answers = match form {
            HeightForm::AsByDay => None,
            _ => Some(self.answers?),
        };
        let rule = (self.dialled, self.group);
        let told = told(rule, (evening, moved), self.left, answers)?;
        let own = self.own[form as usize][self.lent_by(form, dice, moved)];
        Some(told + own).filter(|changed| changed.is_finite())
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/paths_night_smiles.rs"]
pub(crate) mod tests;
