use crate::archive::chain::columns::Side;
use crate::whatif::average::Moment;
use crate::whatif::cut::{Cut, cut};
use crate::whatif::days::Day;
use crate::whatif::fast::{FAST, largest_within_an_hour};
use crate::whatif::form::{Group, Way};
use crate::whatif::judge::{FIRST_START, Missed, Timed, add_missed};
use crate::whatif::quotes::{Part, QuoteDay, QuoteFrame};
use crate::whatif::spot::MINUTE;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use time::Date;

const SHARES: f64 = 1e6;
const RUPEES: f64 = 1e4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Speed {
    Usual,
    Quick,
    Fast,
}

impl Speed {
    pub const ALL: [Self; 3] = [Self::Usual, Self::Quick, Self::Fast];

    fn of(usual_moves: f64) -> Self {
        match usual_moves {
            speed if speed < 1.0 => Self::Usual,
            speed if speed <= 2.0 => Self::Quick,
            _ => Self::Fast,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Usual => "below_1",
            Self::Quick => "1_to_2",
            Self::Fast => "above_2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reach {
    Half,
    One,
    Two,
    Beyond,
}

impl Reach {
    pub const ALL: [Self; 4] = [Self::Half, Self::One, Self::Two, Self::Beyond];

    fn of(usual_moves: f64) -> Self {
        match usual_moves {
            reach if reach < 0.5 => Self::Half,
            reach if reach < 1.0 => Self::One,
            reach if reach < 2.0 => Self::Two,
            _ => Self::Beyond,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Half => "to_half",
            Self::One => "to_1",
            Self::Two => "to_2",
            Self::Beyond => "beyond_2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub in_the_money: bool,
    pub group: Group,
    pub speed: Speed,
    pub reach: Reach,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub place: Place,
    pub side: Side,
    pub way: Way,
    pub rupees: f32,
    pub share: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpreadsOfDay {
    pub date: Date,
    pub days_left: usize,
    pub largest: [f64; Way::ALL.len()],
    pub minutes: usize,
    pub spreads: Vec<Spread>,
    pub uncounted: Missed,
}

pub fn spreads_of(day: Day, quotes: &QuoteDay, timed: &Timed) -> SpreadsOfDay {
    let (hours, minutes) = (timed.hours, &quotes.minutes);
    let mut found = SpreadsOfDay {
        date: day.date,
        days_left: day.days_left,
        largest: Way::ALL.map(|way| largest_within_an_hour(minutes, hours, way)),
        minutes: 0,
        spreads: Vec::new(),
        uncounted: quotes.missed.clone(),
    };
    for (end, frame) in quotes.frames.range(hours.open + FIRST_START..) {
        match Now::at(quotes, timed, *end, frame) {
            Ok(now) => {
                let group = Group::of(&day, timed.clock.settles(), *end);
                found.minutes += 1;
                found.add(frame, &now, group);
            }
            Err(reason) => found.miss(format!("minute_{reason}")),
        }
    }
    found
}

struct Now {
    cut: Cut,
    speed: Speed,
    way: Way,
}

impl Now {
    fn at(
        quotes: &QuoteDay,
        timed: &Timed,
        end: u64,
        frame: &QuoteFrame,
    ) -> Result<Self, &'static str> {
        let minutes = &quotes.minutes;
        let before = minutes.at(end - MINUTE).ok_or("no_index")?;
        let moment = timed.moment(minutes, end).ok_or("no_index")?;
        let cut = cut(&frame.prices(None), moment).map_err(|reason| reason.name())?;
        let usual = cut.height * timed.clock.between(end - MINUTE, end).sqrt();
        Ok(Self {
            speed: speed((before, moment.index), usual),
            way: Way::of(before, moment.index),
            cut,
        })
    }

    fn reach(&self, strike: f64) -> (Side, Reach) {
        let stands = (self.cut.forward, self.cut.height);
        reach(&self.cut.moment, stands, strike)
    }
}

pub(super) fn reach(moment: &Moment, (forward, height): (f64, f64), strike: f64) -> (Side, Reach) {
    let strike = moment.settling.strike(strike);
    let out_of_the_money = match strike < forward {
        true => Side::Put,
        false => Side::Call,
    };
    let reach = match strike > 0.0 {
        true => (strike / forward).ln().abs() / moment.tau.sqrt() / height,
        false => f64::INFINITY,
    };
    (out_of_the_money, Reach::of(reach))
}

pub(super) fn speed((before, now): (f64, f64), usual: f64) -> Speed {
    Speed::of((now / before - 1.0).abs() / usual)
}

impl SpreadsOfDay {
    fn miss(&mut self, reason: String) {
        *self.uncounted.entry(reason).or_default() += 1;
    }

    fn add(&mut self, frame: &QuoteFrame, now: &Now, group: Group) {
        for (at, strike) in frame.strikes.iter().enumerate() {
            let (out_of_the_money, reach) = now.reach(*strike);
            for side in [Side::Call, Side::Put] {
                let quoted = frame.of(side)[at];
                let (Some(rupees), Some(share)) = (quoted.spread(), quoted.share()) else {
                    self.miss(format!("quote_{}", quoted.name()));
                    continue;
                };
                self.spreads.push(Spread {
                    place: Place {
                        in_the_money: side != out_of_the_money,
                        group,
                        speed: now.speed,
                        reach,
                    },
                    side,
                    way: now.way,
                    rupees: rupees as f32,
                    share: share as f32,
                });
            }
        }
    }
}

type Apart = Option<(Side, Way)>;
type CellKey = (Part, Place, Option<(usize, Way)>);

struct Cell {
    part: Part,
    place: Place,
    apart: Apart,
    days: usize,
    shares: Vec<f32>,
    rupees: Vec<f32>,
}

fn cells(days: &[SpreadsOfDay]) -> Vec<Cell> {
    let mut held: BTreeMap<CellKey, Cell> = BTreeMap::new();
    for day in days {
        let Some(part) = Part::of(day.date) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        for spread in &day.spreads {
            let place = spread.place;
            for apart in [None, Some((spread.side, spread.way))] {
                let key = (part, place, apart.map(|(side, way)| (side as usize, way)));
                let cell = held.entry(key).or_insert_with(|| Cell {
                    part,
                    place,
                    apart,
                    days: 0,
                    shares: Vec::new(),
                    rupees: Vec::new(),
                });
                cell.days += usize::from(seen.insert(key));
                cell.shares.push(spread.share);
                cell.rupees.push(spread.rupees);
            }
        }
    }
    let mut cells: Vec<Cell> = held.into_values().collect();
    for cell in &mut cells {
        cell.shares.sort_by(f32::total_cmp);
        cell.rupees.sort_by(f32::total_cmp);
    }
    cells
}

impl Cell {
    fn option(&self) -> &'static str {
        match self.apart {
            None => "both",
            Some((Side::Call, _)) => "call",
            Some((Side::Put, _)) => "put",
        }
    }

    fn minute(&self) -> &'static str {
        self.apart.map_or("any", |(_, way)| way.name())
    }

    fn spreading(&self) -> (Spreading, Spreading) {
        let share = Spreading::of(&self.shares, SHARES);
        (share, Spreading::of(&self.rupees, RUPEES))
    }
}

struct Spreading {
    middle: f64,
    mean: f64,
    high: f64,
}

impl Spreading {
    fn of(sorted: &[f32], parts: f64) -> Self {
        let at = |share: usize| {
            let at = (sorted.len() * share / 100).min(sorted.len() - 1);
            f64::from(sorted[at])
        };
        let sum: f64 = sorted.iter().map(|value| f64::from(*value)).sum();
        let rounded = |value: f64| (value * parts).round() / parts;
        Self {
            middle: rounded(at(50)),
            mean: rounded(sum / sorted.len() as f64),
            high: rounded(at(90)),
        }
    }
}

pub fn spreads_json(days: &[SpreadsOfDay]) -> Value {
    let parts = Part::ALL.into_iter().map(|part| {
        let held = days.iter().filter(|day| Part::of(day.date) == Some(part));
        let held: Vec<&SpreadsOfDay> = held.collect();
        let mut uncounted = Missed::new();
        for day in &held {
            add_missed(&mut uncounted, &day.uncounted);
        }
        let near = held.iter().filter(|day| day.days_left <= 1);
        let fast = |way: Way| {
            let fast = |day: &&&SpreadsOfDay| day.largest[way as usize] >= FAST;
            near.clone().filter(fast).count()
        };
        let summed = json!({
            "days": held.len(),
            "first": held.iter().map(|day| day.date).min().map(|date| date.to_string()),
            "last": held.iter().map(|day| day.date).max().map(|date| date.to_string()),
            "days_with_0_or_1_left": near.clone().count(),
            "fast_falls": fast(Way::Fall),
            "fast_rises": fast(Way::Rise),
            "minutes": held.iter().map(|day| day.minutes).sum::<usize>(),
            "quotes": held.iter().map(|day| day.spreads.len()).sum::<usize>(),
            "uncounted": uncounted,
        });
        (part.name().to_string(), summed)
    });
    let rows = cells(days).into_iter().map(|cell| {
        let (share, rupees) = cell.spreading();
        json!({
            "part": cell.part.name(),
            "in_the_money": cell.place.in_the_money,
            "option": cell.option(),
            "minute": cell.minute(),
            "group": cell.place.group.name(),
            "speed": cell.place.speed.name(),
            "reach": cell.place.reach.name(),
            "days": cell.days,
            "quotes": cell.shares.len(),
            "share_middle": share.middle,
            "share_mean": share.mean,
            "share_90": share.high,
            "rupees_middle": rupees.middle,
            "rupees_mean": rupees.mean,
            "rupees_90": rupees.high,
        })
    });
    json!({
        "days": parts.collect::<Map<String, Value>>(),
        "cells": rows.collect::<Vec<Value>>(),
    })
}

pub fn spreads_csv(days: &[SpreadsOfDay]) -> String {
    let mut text = String::from(
        "part,in_the_money,option,minute,group,speed,reach,days,quotes,share_middle,share_mean,share_90,\
         rupees_middle,rupees_mean,rupees_90\n",
    );
    for cell in cells(days) {
        let place = cell.place;
        let (share, rupees) = cell.spreading();
        let written = writeln!(
            text,
            "{},{},{},{},{},{},{},{},{},{:.6},{:.6},{:.6},{:.4},{:.4},{:.4}",
            cell.part.name(),
            place.in_the_money,
            cell.option(),
            cell.minute(),
            place.group.name(),
            place.speed.name(),
            place.reach.name(),
            cell.days,
            cell.shares.len(),
            share.middle,
            share.mean,
            share.high,
            rupees.middle,
            rupees.mean,
            rupees.high,
        );
        debug_assert!(written.is_ok());
    }
    text
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/spreads.rs"]
mod tests;
