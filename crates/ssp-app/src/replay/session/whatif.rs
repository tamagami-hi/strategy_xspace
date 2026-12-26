use super::Session;
use crate::replay::day::ReplayDay;
use crate::replay::grid::MILLIS;
use crate::replay::step_day::StepDay;
use crate::replay::whatif::drawer::Drawer;
use crate::replay::whatif::engine::{near, rule_of};
use crate::replay::whatif::shelf::{Refused, Shelf};
use crate::replay::whatif::{NotSet, Real, RealAsked, There, WhatIfAsked};
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::whatif::known::{Known, NotKnown};
use ssp_core::whatif::peak::{NoPeak, Peak, Peaks};
use ssp_core::whatif::played::PlayedDay;
use ssp_core::whatif::priced::NotPriced;
use ssp_core::whatif::spot::{Hours, MINUTE};
use ssp_core::whatif::start::Start;
use ssp_core::whatif::why::on_the_day;
use std::sync::Arc;
use uuid::Uuid;

const PAISE: f64 = 100.0;

pub(in crate::replay) enum Played {
    Minutes(Arc<CandleReplayDay>),
    Seconds(Arc<DayColumns>),
}

impl Played {
    pub(in crate::replay) fn of(day: &ReplayDay) -> Option<Self> {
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
        }
    }
}

pub(in crate::replay) struct WhatIfSide {
    pub(in crate::replay) id: Uuid,
    pub(in crate::replay) played: Option<Played>,
    pub(in crate::replay) shelf: Arc<Shelf>,
}

pub(super) struct Drawing {
    start: Arc<Start>,
    drawer: Arc<Drawer>,
    made: u64,
    told: u64,
}

fn ended(hours: Hours, second: u64) -> Result<u64, NotSet> {
    let minutes = second.saturating_sub(hours.open) / MINUTE;
    match hours.open + minutes * MINUTE {
        ends if ends <= hours.open => Err(NotSet::NoMinuteYet),
        ends if ends >= hours.close => Err(NotSet::TooLate),
        ends => Ok(ends),
    }
}

fn peak(day: &impl PlayedDay, asked: &RealAsked) -> Result<Peak, &'static str> {
    let (setting, known) = (&asked.shown.setting, &asked.shown.picture.known);
    let dialled = rule_of(&asked.desk.installed, known).map_err(NotKnown::name)?;
    let peaks = Peaks::read(day, known, &setting.start.behind, &dialled);
    peaks.of(&asked.legs).map_err(NoPeak::name)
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
    Real {
        peak: peak(day, asked),
        there: there(day, asked, reached),
    }
}

impl<D: StepDay> Session<'_, D> {
    pub(in crate::replay) fn real(&self, asked: &RealAsked) -> Option<Real> {
        let reached = self.replay.second();
        let played = self.what_if.played.as_ref();
        let played = played.filter(|_| asked.shown.picture.known.second() <= reached)?;
        Some(match played {
            Played::Minutes(day) => real(day.as_ref(), asked, reached),
            Played::Seconds(day) => real(day.as_ref(), asked, reached),
        })
    }

    pub(in crate::replay) fn what_if_asked(&mut self, asked: WhatIfAsked) -> Result<u64, NotSet> {
        let WhatIfAsked::Set { asked, drawer } = asked else {
            self.drawing = None;
            self.what_if.shelf.clear();
            return Ok(0);
        };
        let manual = self.manual.as_ref().ok_or(NotSet::FollowsAStrategy)?;
        if !manual.book_at(self.replay.last()).legs().is_empty() {
            return Err(NotSet::HasOrders);
        }
        let second = self.replay.second();
        let start = Arc::clone(&asked.start);
        let made = ended(start.hours(), second)?;
        let played = self.what_if.played.as_ref();
        let played = played.ok_or(NotSet::NotKnown(NotKnown::NoChain))?;
        let known = played.known(&start, made).map_err(NotSet::NotKnown)?;
        let shelf = &self.what_if.shelf;
        let number = shelf.set(asked, known, second);
        drawer.add(self.what_if.id, shelf);
        self.drawing = Some(Drawing {
            start,
            drawer,
            made,
            told: 0,
        });
        Ok(number)
    }

    pub(super) fn draw_on(&mut self, is_backwards: bool) {
        let second = self.replay.second();
        let Some(drawing) = self.drawing.as_mut() else {
            return;
        };
        let shelf = &self.what_if.shelf;
        match is_backwards {
            true => shelf.rewind(second),
            false => shelf.reach(second),
        }
        let made = ended(drawing.start.hours(), second);
        let Some(made) = made.ok().filter(|made| *made != drawing.made) else {
            return;
        };
        drawing.made = made;
        let played = self.what_if.played.as_ref();
        let known = played.map(|played| played.known(&drawing.start, made));
        match known.unwrap_or(Err(NotKnown::NoChain)) {
            Ok(known) => {
                shelf.hand(known);
                drawing.drawer.wake();
            }
            Err(why) => shelf.refuse(Refused {
                reason: why.name(),
                words: why.to_string(),
                second: made,
            }),
        }
    }

    pub(in crate::replay) fn has_what_if_news(&self) -> bool {
        let told = self.what_if.shelf.told();
        self.drawing
            .as_ref()
            .is_some_and(|drawing| drawing.told != told)
    }

    pub(super) fn what_if_view(&mut self, spot_paise: Option<i64>) -> Value {
        let shelf = &self.what_if.shelf;
        let Some(drawing) = self.drawing.as_mut() else {
            return Value::Null;
        };
        drawing.told = shelf.told();
        let second = self.replay.second();
        let by_the_second = matches!(self.what_if.played, Some(Played::Seconds(_)));
        let real = spot_paise.filter(|_| by_the_second);
        let shown = shelf.shown();
        let stands = real.zip(shown).and_then(|(spot, shown)| {
            let (below, path) = near(&shown.picture, second, spot as f64 / PAISE)?;
            Some(json!({"ts": second * MILLIS, "below": below, "path": path}))
        });
        let is_at_another = drawing.drawer.is_at_another(self.what_if.id);
        shelf.state(is_at_another, stands.unwrap_or(Value::Null))
    }
}
