use crate::whatif::alike::LEAST_PAST_DAYS;
use crate::whatif::events::kinds::Night;
use crate::whatif::past_day::NightKind;
use crate::whatif::past_table::DayThen;
use crate::whatif::paths::Paths;

const PERCENT: f64 = 100.0;
const VIX_IS_STEADY_AFTER: u16 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    pub seen_at: u16,
    pub from: u16,
    pub to: u16,
}

impl Span {
    pub fn moved(self, from: u16, to: u16) -> Option<Self> {
        let shift = |minute: u16| (minute + to).checked_sub(from);
        Some(Self {
            seen_at: shift(self.seen_at).unwrap_or_default(),
            from: shift(self.from)?,
            to: shift(self.to)?,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct DayBefore<'a> {
    pub then: DayThen<'a>,
    pub closes: u16,
    pub evening: Option<DayThen<'a>>,
}

impl DayBefore<'_> {
    pub fn went(&self, from: u16, to: u16) -> Option<f64> {
        if from < self.then.minutes().start || from >= to || to > self.closes {
            return None;
        }
        let began = self.then.spot_paise(from)?;
        let mut furthest = 0.0;
        for minute in from + 1..=to {
            let away = away(self.then.spot_paise(minute)?, began);
            furthest = f64::max(furthest, away.abs());
        }
        Some(furthest)
    }

    pub fn by_vix(&self, span: Span) -> Option<f64> {
        Some(self.went(span.from, span.to)? / self.vix(span.seen_at)?)
    }

    fn vix(&self, minute: u16) -> Option<f64> {
        let vix = match minute < self.then.minutes().start + VIX_IS_STEADY_AFTER {
            true => self.evening?.last_vix_x100(),
            false => self.then.vix_x100(minute),
        };
        vix.map(|vix| vix / PERCENT).filter(|vix| *vix > 0.0)
    }

    pub fn night(&self) -> Option<Night> {
        let evening = self.evening?;
        let opened = self.then.spot_paise(self.then.minutes().start)?;
        Some(Night {
            kind: NightKind::between(evening.date(), self.then.date()),
            percent: away(opened, last_spot(&evening)?),
            vix: self.vix(self.then.minutes().start)?,
        })
    }

    pub fn since_the_evening(&self) -> Option<f64> {
        let evening = last_spot(&self.evening?)?;
        let held = (self.then.minutes().start..=self.closes)
            .filter_map(|minute| self.then.spot_paise(minute));
        held.map(|level| away(level, evening).abs())
            .reduce(f64::max)
    }
}

pub(super) fn away(level: f64, from: f64) -> f64 {
    (level / from - 1.0) * PERCENT
}

fn last_spot(day: &DayThen<'_>) -> Option<f64> {
    let mut minutes = day.minutes().rev();
    minutes.find_map(|minute| day.spot_paise(minute))
}

pub(super) fn drawn(paths: &Paths, from: usize, to: usize) -> Option<f64> {
    let began = paths.spot(from);
    let mut furthest = vec![0.0_f32; paths.count];
    for minute in from + 1..=to {
        let levels = paths.spot(minute).iter().zip(began);
        for (furthest, (level, began)) in furthest.iter_mut().zip(levels) {
            *furthest = furthest.max((level / began - 1.0).abs());
        }
    }
    let alive = furthest.iter().zip(began).filter(|(_, at)| !at.is_nan());
    let furthest = alive.map(|(furthest, _)| f64::from(*furthest) * PERCENT);
    middle(furthest.collect()).filter(|middle| *middle > 0.0)
}

pub(super) fn middle(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let (low, high) = (values.len().checked_sub(1)? / 2, values.len() / 2);
    Some((values[low] + values[high]) / 2.0)
}

pub(super) struct Usual<'a> {
    days: Vec<DayBefore<'a>>,
    read: Vec<(Span, Option<f64>)>,
}

impl<'a> Usual<'a> {
    pub fn of(days: Vec<DayBefore<'a>>) -> Self {
        Self {
            days,
            read: Vec::new(),
        }
    }

    pub fn at(&mut self, span: Span) -> Option<f64> {
        if let Some((_, usual)) = self.read.iter().find(|(read, _)| *read == span) {
            return *usual;
        }
        let days = self.days.iter();
        let went: Vec<f64> = days.filter_map(|day| day.by_vix(span)).collect();
        let enough = went.len() >= LEAST_PAST_DAYS;
        let usual = middle(went).filter(|usual| enough && *usual > 0.0);
        self.read.push((span, usual));
        usual
    }

    pub fn times(
        &mut self,
        day: &DayBefore<'_>,
        (then, now): (Span, Span),
        told: f64,
    ) -> Option<f64> {
        let times = day.by_vix(then)? / told;
        match then == now {
            true => Some(times),
            false => Some(times * self.at(now)? / self.at(then)?),
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/events/went.rs"]
pub(crate) mod tests;
