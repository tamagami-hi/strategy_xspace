use crate::replay::day::ReplayDay;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::drawer::Drawer;
use crate::replay::whatif::engine::{near, rule_of};
use crate::replay::whatif::shelf::{Asked, Refused, Shelf};
use crate::replay::whatif::{NotSet, Real, RealAsked, There, first_start};
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::live::day::RunningDay;
use ssp_core::whatif::highest::Seen;
use ssp_core::whatif::known::{Known, NotKnown};
use ssp_core::whatif::peak::{NoPeak, Peaks};
use ssp_core::whatif::played::PlayedDay;
use ssp_core::whatif::priced::NotPriced;
use ssp_core::whatif::spot::{Hours, MINUTE};
use ssp_core::whatif::start::Start;
use ssp_core::whatif::why::on_the_day;
use std::sync::Arc;
use uuid::Uuid;

const PAISE: f64 = 100.0;
pub const LIVE_STOPS_BEFORE_THE_CLOSE: u64 = MINUTE;

pub enum Played {
    Minutes(Arc<CandleReplayDay>),
    Seconds(Arc<DayColumns>),
    Running(Arc<RunningDay>),
}

struct Drawing {
    start: Arc<Start>,
    drawer: Arc<Drawer>,
    made: Option<u64>,
    told: u64,
}

pub struct WhatIfSide {
    id: Uuid,
    played: Option<Played>,
    shelf: Arc<Shelf>,
    drawing: Option<Drawing>,
}

impl Played {
    pub fn of(day: &ReplayDay) -> Option<Self> {
        match day {
            ReplayDay::Candles(day) => Some(Self::Minutes(Arc::clone(day))),
            ReplayDay::Chain(day) => Some(Self::Seconds(Arc::clone(day))),
            ReplayDay::Stock(_) => None,
        }
    }

    fn known(&self, start: &Start, second: u64) -> Result<Known, NotKnown> {
        match self {
            Self::Minutes(day) => start.known(day.as_ref(), second),
            Self::Seconds(day) => start.known(day.as_ref(), second),
            Self::Running(day) => start.known(day.as_ref(), second),
        }
    }

    fn real(&self, asked: &RealAsked, reached: u64) -> Real {
        match self {
            Self::Minutes(day) => real(day.as_ref(), asked, reached),
            Self::Seconds(day) => real(day.as_ref(), asked, reached),
            Self::Running(day) => real(day.as_ref(), asked, reached),
        }
    }

    fn stops_before_the_close(&self) -> u64 {
        match self {
            Self::Minutes(_) | Self::Seconds(_) => 0,
            Self::Running(_) => LIVE_STOPS_BEFORE_THE_CLOSE,
        }
    }
}

fn minute_of(hours: Hours, second: u64) -> u64 {
    hours.open + second.saturating_sub(hours.open) / MINUTE * MINUTE
}

fn ended(hours: Hours, second: u64, stops_before: u64) -> Result<u64, NotSet> {
    let first = first_start(hours);
    match minute_of(hours, second) {
        ends if ends < first => Err(NotSet::TooEarly(first)),
        ends if ends + stops_before >= hours.close => Err(NotSet::TooLate),
        ends => Ok(ends),
    }
}

fn peaks<T>(
    day: &impl PlayedDay,
    asked: &RealAsked,
    read: impl FnOnce(&Peaks<'_>) -> T,
) -> Result<T, &'static str> {
    let (setting, known) = (&asked.shown.setting, &asked.shown.picture.known);
    let dialled = rule_of(&asked.desk.installed, known).map_err(NotKnown::name)?;
    Ok(read(&Peaks::read(
        day,
        known,
        &setting.start.behind,
        &dialled,
    )))
}

fn there(day: &impl PlayedDay, asked: &RealAsked, reached: u64) -> Result<There, &'static str> {
    if asked.second > reached {
        return Err(NotPriced::NotReachedYet.name());
    }
    let (start, known) = (&asked.shown.setting.start, &asked.shown.picture.known);
    let there = start.known(day, asked.second).map_err(NotKnown::name)?;
    Ok(There {
        why: on_the_day(day, (known, &there), &start.behind, &asked.legs),
        known: there,
    })
}

fn real(day: &impl PlayedDay, asked: &RealAsked, reached: u64) -> Real {
    let legs = asked.legs.as_slice();
    let read = peaks(day, asked, |peaks| (peaks.of(legs), peaks.seen(legs)));
    let peak = read.and_then(|(peak, _)| peak.map_err(NoPeak::name));
    Real {
        peak,
        seen: read.map_or_else(|_| Seen::default(), |(_, seen)| seen),
        there: there(day, asked, reached),
    }
}

impl WhatIfSide {
    pub fn new(id: Uuid, played: Option<Played>, shelf: Arc<Shelf>) -> Self {
        Self {
            id,
            played,
            shelf,
            drawing: None,
        }
    }

    pub fn play(&mut self, played: Played) {
        self.played = Some(played);
    }

    pub fn is_drawing(&self) -> bool {
        self.drawing.is_some()
    }

    pub fn put_down(&mut self) {
        self.drawing = None;
        self.shelf.clear();
    }

    pub fn real(&self, asked: &RealAsked, reached: u64) -> Option<Real> {
        let played = self.played.as_ref();
        let played = played.filter(|_| asked.shown.picture.known.second() <= reached);
        played.map(|played| played.real(asked, reached))
    }

    pub fn with_line(&self, asked: &Asked) -> Option<u64> {
        let drawing = self.drawing.as_ref()?;
        let seed = self.shelf.setting()?.seed;
        let is_its = Arc::ptr_eq(&drawing.start, &asked.start) && seed == asked.seed;
        let number = is_its.then(|| self.shelf.with_line(asked.line.clone()))?;
        drawing.drawer.wake();
        number
    }

    pub fn set(
        &mut self,
        (asked, drawer): (Asked, Arc<Drawer>),
        second: u64,
    ) -> Result<u64, NotSet> {
        let start = Arc::clone(&asked.start);
        let stops_before = self
            .played
            .as_ref()
            .map_or(0, Played::stops_before_the_close);
        let made = ended(start.hours(), second, stops_before)?;
        let played = self.played.as_ref();
        let played = played.ok_or(NotSet::NotKnown(NotKnown::NoChain))?;
        let known = played.known(&start, made).map_err(NotSet::NotKnown)?;
        let number = self.shelf.set(asked, known, second);
        drawer.add(self.id, &self.shelf);
        self.drawing = Some(Drawing {
            start,
            drawer,
            made: Some(made),
            told: 0,
        });
        Ok(number)
    }

    pub fn go_on(&mut self, second: u64, is_backwards: bool) {
        let Some((drawing, played)) = self.drawing.as_mut().zip(self.played.as_ref()) else {
            return;
        };
        match is_backwards {
            true => self.shelf.rewind(second),
            false => self.shelf.reach(second),
        }
        let (hours, stops_before) = (drawing.start.hours(), played.stops_before_the_close());
        let minute = minute_of(hours, second);
        if drawing.made == Some(minute) {
            return;
        }
        let known = ended(hours, second, stops_before)
            .and_then(|made| (played.known(&drawing.start, made)).map_err(NotSet::NotKnown));
        if matches!(known, Err(NotSet::TooLate)) {
            return;
        }
        drawing.made = Some(minute);
        match known {
            Ok(known) => {
                self.shelf.hand(known);
                drawing.drawer.wake();
            }
            Err(why) => self.shelf.refuse(Refused {
                reason: why.name(),
                words: why.words(),
                second: minute,
            }),
        }
    }

    pub fn has_news(&self) -> bool {
        let told = self.shelf.told();
        let drawing = self.drawing.as_ref();
        drawing.is_some_and(|drawing| drawing.told != told)
    }

    pub fn drawn_at(&self) -> Option<u64> {
        let shown = self.shelf.shown()?;
        Some(shown.picture.known.second())
    }

    pub fn view(&mut self, second: u64, spot_paise: Option<i64>) -> Value {
        let Some(drawing) = self.drawing.as_mut() else {
            return Value::Null;
        };
        drawing.told = self.shelf.told();
        let by_the_second = !matches!(self.played, Some(Played::Minutes(_)));
        let real = spot_paise.filter(|_| by_the_second);
        let shown = self.shelf.shown();
        let stands = real.zip(shown).and_then(|(spot, shown)| {
            let (below, path) = near(&shown.picture, second, spot as f64 / PAISE)?;
            Some(json!({"ts": second * MILLIS, "below": below, "path": path}))
        });
        let is_at_another = drawing.drawer.is_at_another(self.id);
        self.shelf
            .state(is_at_another, stands.unwrap_or(Value::Null))
    }
}
