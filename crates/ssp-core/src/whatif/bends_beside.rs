use crate::archive::chain::columns::Side;
use crate::whatif::bends_in_time::Judged as Answer;
use crate::whatif::cells::priced;
use crate::whatif::errors::{Dialled, Distance, NO_DIAL};
use crate::whatif::form::After;
use crate::whatif::judge::{Judged, Missed, OUTSIDE};
use crate::whatif::redraw::{SEED, drawn, middle_90};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::Date;

const A_TENTH: f64 = 0.10;
const IN_90_OF_100: usize = 10;
const WORSE_NEAR_BY: f64 = 0.005;
const WORSE_FURTHER_OUT: f64 = 0.02;
const JUDGED_AFTER: [After; 3] = [After::Sixty, After::Long, After::Close];
const ABOUT: &str = "the rule that was named and the one made here with what the usual smile gains, \
    from the same starts on the same options, on the days with 0 and 1 day left of the years that \
    have a usual smile; the rupees by which each misses the premiums after 60 and 135 minutes and \
    at the close, added up, nothing that is settled; further out: 1 to 3% away, near: up to 1%. \
    less: the part of the miss that the gain takes away; whole weeks are drawn again. passed: \
    single predictions do not get worse, near and further out each by itself, by more than \
    worse_at_most in 95 of 100 redraws. This is one half of the question; whether the average is \
    right is said by check whatif time --bends, under with_the_bend. a_tenth_less: whether further \
    out at least 0.10 less is missed in 90 of 100; it judges nothing";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Out {
    Near,
    Further,
}

impl Out {
    const ALL: [Self; 2] = [Self::Near, Self::Further];

    fn of(distance: f64) -> Option<Self> {
        match Distance::of(distance) {
            Distance::Near | Distance::Middle => Some(Self::Near),
            Distance::Far => Some(Self::Further),
            Distance::Beyond => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Near => "near",
            Self::Further => "further_out",
        }
    }
}

type Place = (Out, bool, After);

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Missing {
    pub options: u32,
    pub rupees: [f64; 2],
}

impl Missing {
    fn add(&mut self, times: f64, other: &Self) {
        self.options += other.options;
        for (sum, rupees) in self.rupees.iter_mut().zip(other.rupees) {
            *sum += times * rupees;
        }
    }

    fn less(&self) -> Option<f64> {
        let [today, bent] = self.rupees;
        (today > 0.0).then(|| 1.0 - bent / today)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayBeside {
    pub date: Date,
    pub days_left: usize,
    pub places: BTreeMap<Place, Missing>,
    pub missed: Missed,
}

pub fn beside(day: &Judged, start_every: u64, rules: [&dyn Dialled; 2]) -> DayBeside {
    let mut missed = Missed::new();
    let mut places: BTreeMap<Place, Missing> = BTreeMap::new();
    let mut lost: BTreeMap<&str, u64> = BTreeMap::new();
    day.each_pair(start_every, &mut missed, |pair| {
        let is_judged = JUDGED_AFTER.contains(&pair.key.after) && !pair.ahead.is_settled();
        if !is_judged {
            return;
        }
        let usual_days = pair.ahead.usual_days();
        let [today, bent] =
            rules.map(|held| held.rule(pair.key, pair.minutes, day.vix, usual_days));
        let Some(rules) = today.zip(bent) else {
            *lost.entry(NO_DIAL).or_default() += 1;
            return;
        };
        for contract in &pair.contracts {
            let Some(out) = Out::of(contract.distance) else {
                continue;
            };
            let off = [rules.0, rules.1].map(|rule| (priced(contract, rule) - contract.real).abs());
            let reason = match off.map(f64::is_nan) {
                [false, false] => {
                    let place = (out, contract.side == Side::Put, pair.key.after);
                    let one = Missing {
                        options: 1,
                        rupees: off,
                    };
                    places.entry(place).or_default().add(1.0, &one);
                    continue;
                }
                [true, true] => OUTSIDE,
                [false, true] => "contract_priced_only_without_the_bend",
                [true, false] => "contract_priced_only_with_the_bend",
            };
            *lost.entry(reason).or_default() += 1;
        }
    });
    for (reason, count) in lost {
        *missed.entry(reason.to_string()).or_default() += count;
    }
    DayBeside {
        date: day.day.date,
        days_left: day.day.days_left,
        places,
        missed,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Less {
    pub of: Missing,
    pub less: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub in_90: Option<f64>,
}

fn less(
    days: &[DayBeside],
    wanted: impl Fn(&DayBeside, &Place) -> bool,
    redraws: usize,
    seed: u64,
) -> Less {
    let mut weeks: BTreeMap<(i32, u8), Missing> = BTreeMap::new();
    for day in days {
        let (year, week, _) = day.date.to_iso_week_date();
        for (_, missing) in day.places.iter().filter(|(place, _)| wanted(day, place)) {
            weeks.entry((year, week)).or_default().add(1.0, missing);
        }
    }
    let weeks: Vec<Missing> = weeks.into_values().collect();
    let all = |count: &dyn Fn(usize) -> f64| {
        let mut all = Missing::default();
        for (at, week) in weeks.iter().enumerate() {
            all.add(count(at), week);
        }
        all
    };
    let mut again = Vec::with_capacity(redraws);
    drawn(weeks.len(), redraws, SEED ^ seed, |counts| {
        again.extend(all(&|at| f64::from(counts[at])).less());
    });
    again.sort_by(f64::total_cmp);
    let of = all(&|_| 1.0);
    Less {
        less: of.less(),
        of,
        in_90: again.get(again.len() / IN_90_OF_100).copied(),
        range: middle_90(again),
    }
}

fn is_no_worse(found: &Less, by: f64) -> Option<bool> {
    found.range.map(|[worst, _]| worst >= -by)
}

fn near_and_further(days: &[DayBeside], redraws: usize) -> [Less; 2] {
    Out::ALL.map(|out| less(days, |_, place| place.0 == out, redraws, out as u64))
}

fn answer([near, further]: &[Less; 2]) -> Answer {
    let no_worse = is_no_worse(near, WORSE_NEAR_BY).zip(is_no_worse(further, WORSE_FURTHER_OUT));
    match no_worse {
        Some((true, true)) => Answer::Passed,
        Some(_) => Answer::Failed,
        None => Answer::NotRead,
    }
}

pub fn judged_beside(days: &[DayBeside], redraws: usize) -> Answer {
    answer(&near_and_further(days, redraws))
}

pub fn beside_json(days: &[DayBeside], redraws: usize) -> Value {
    let both = near_and_further(days, redraws);
    let row = |of: &str, out: Out, found: &Less| {
        json!({
            "of": of,
            "strikes": out.name(),
            "options": found.of.options,
            "rupees_missed_without": found.of.rupees[0],
            "rupees_missed_with": found.of.rupees[1],
            "less": found.less,
            "range": found.range,
            "less_in_90_of_100": found.in_90,
        })
    };
    let mut rows: Vec<Value> = Vec::new();
    for (out, all) in Out::ALL.into_iter().zip(&both) {
        rows.push(row("all", out, all));
        let mut apart = |of: &str, wanted: &dyn Fn(&DayBeside, &Place) -> bool| {
            let wanted = |day: &DayBeside, place: &Place| place.0 == out && wanted(day, place);
            let seed = (rows.len() as u64) << 8;
            rows.push(row(of, out, &less(days, wanted, redraws, seed)));
        };
        apart("puts", &|_, place| place.1);
        apart("calls", &|_, place| !place.1);
        apart("0_days_left", &|day, _| day.days_left == 0);
        apart("1_day_left", &|day, _| day.days_left == 1);
        for after in JUDGED_AFTER {
            let name = format!("after_{}", after.name());
            apart(&name, &|_, place| place.2 == after);
        }
    }
    let [_, further] = &both;
    let mut missed = Missed::new();
    for (reason, count) in days.iter().flat_map(|day| &day.missed) {
        *missed.entry(reason.clone()).or_default() += count;
    }
    json!({
        "about": ABOUT,
        "days": days.len(),
        "answer": answer(&both).name(),
        "worse_at_most": {"near": WORSE_NEAR_BY, "further_out": WORSE_FURTHER_OUT},
        "a_tenth_less": further.in_90.map(|less| less >= A_TENTH),
        "rows": rows,
        "missed": missed,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bends_beside.rs"]
pub(crate) mod tests;
