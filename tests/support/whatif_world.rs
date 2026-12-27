use super::whatif_files::{Made, write_chain, write_index};
use serde_json::{Value, json};
use ssp_core::clock::unix_second;
use ssp_core::exchange::Exchange;
use ssp_core::sweep::seeded::SplitMix64;
use ssp_core::tables::{DayKind, HolidayRow};
use ssp_core::whatif::form::{Dial, Form, Group, Key, Kind, Shape, Way};
use ssp_core::whatif::inputs::Inputs;
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::past::{PastMinute, Smile};
use ssp_core::whatif::past_file::add_days;
use ssp_core::whatif::rule::{ChosenRule, FIRST_VERSION, KeyDial, YearDials};
use ssp_core::whatif::spreads::{Reach, Speed};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::macros::{date, time};
use time::{Date, Weekday};

pub const DAY: Date = date!(2026 - 08 - 28);
pub const EXPIRY: Date = date!(2026 - 09 - 01);
pub const RUNNING: Date = date!(2026 - 12 - 28);
pub const RUNNING_EXPIRY: Date = date!(2026 - 12 - 29);
pub const MINUTE: u64 = 60;
pub const INDEX_MINUTES: usize = 360;
pub const OPENS_AT: i64 = 2_500_000;
pub const VIX: i64 = 1_400;
pub const WHOLE: usize = 375;
const OPTION_MINUTES: usize = 385;
const SHUT_FROM: Date = date!(2026 - 09 - 01);
const HOLIDAY: Date = date!(2026 - 12 - 25);
const FIRST: Date = date!(2025 - 09 - 01);
const EARLIEST: Date = date!(2022 - 10 - 03);
const AUCTIONS_FROM: Date = date!(2026 - 08 - 03);
const A_MINUTE: f64 = 0.0032;
const TILT: f64 = -0.07;
const HEIGHT: f64 = 0.0085;

pub fn open_of(date: Date) -> u64 {
    unix_second(date, time!(9:15))
}

pub fn ends(minute: u64) -> u64 {
    ends_on(DAY, minute)
}

pub fn ends_on(date: Date, minute: u64) -> u64 {
    open_of(date) + minute * MINUTE
}

fn is_a_weekend(date: &Date) -> bool {
    matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
}

pub fn dates_to(last: Date) -> Vec<Date> {
    dates_between(FIRST, last)
}

fn dates_between(first: Date, last: Date) -> Vec<Date> {
    let every = std::iter::successors(Some(first), |date| date.next_day());
    every
        .take_while(|date| *date <= last)
        .filter(|date| !is_a_weekend(date) && *date != HOLIDAY)
        .collect()
}

pub fn holidays() -> Vec<HolidayRow> {
    vec![HolidayRow {
        date: HOLIDAY,
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }]
}

pub fn levels(date: Date) -> Vec<i64> {
    let mut drawn = SplitMix64::new(date.to_julian_day() as u64);
    let mut step = || {
        let mut part = || (drawn.next_u64() >> 12) as f64 / (1_u64 << 52) as f64;
        (0..12).map(|_| part()).sum::<f64>() - 6.0
    };
    let stops = match date >= AUCTIONS_FROM {
        true => INDEX_MINUTES,
        false => WHOLE,
    };
    let mut level = OPENS_AT as f64;
    let mut levels = vec![OPENS_AT];
    for minute in 1..=OPTION_MINUTES {
        if minute <= stops || minute == WHOLE {
            level *= (VIX as f64 / 10_000.0 * A_MINUTE * step()).exp();
        }
        levels.push(level.round() as i64);
    }
    levels
}

fn left(date: Date) -> (Date, usize) {
    let days = std::iter::successors(Some(date), |date| date.next_day());
    let to: Vec<Date> = days
        .take_while(|day| day.previous_day().unwrap().weekday() != Weekday::Tuesday || *day == date)
        .collect();
    let trading = to.iter().filter(|date| !is_a_weekend(date)).count();
    (to[to.len() - 1], trading - 1)
}

fn wanders(date: Date, at: usize) -> f64 {
    (at as f64 / 25.0 + f64::from(date.ordinal())).sin()
}

fn past_rows(date: Date) -> Vec<PastMinute> {
    let (expiry, days_left) = left(date);
    let levels = levels(date);
    let of = |at: usize| {
        let time_left = days_left as f64 + (WHOLE - at) as f64 / WHOLE as f64;
        let smile = Smile {
            height_left: HEIGHT * time_left.sqrt(),
            tilt: TILT + 0.01 * wanders(date, at),
            bend: None,
        };
        PastMinute {
            date,
            minute: 555 + at as u16,
            expiry,
            days_left: days_left as u16,
            spot_paise: Some(levels[at]),
            vix_x100: Some(VIX),
            smile: (at > 0 && at.is_multiple_of(5) && time_left > 0.0).then_some(smile),
            gap: Some(0.0004 * wanders(date, at)),
        }
    };
    (0..=WHOLE).map(of).collect()
}

pub fn dial_of(key: Key) -> KeyDial {
    let answer = match key.way {
        Way::Fall => 0.6,
        Way::Rise => 0.4,
    };
    KeyDial {
        key,
        time: 0.3,
        time_range: Some([0.2, 0.4]),
        drift: 0.01,
        drift_range: Some([0.0, 0.02]),
        drift_inside: true,
        bend: None,
        dial: Dial::One { dial: answer },
        ranges: vec![[answer - 0.1, answer + 0.1]],
        days: 700,
        from: Group::More,
        inside: true,
    }
}

pub fn rule(years: &[i32]) -> ChosenRule {
    let of_year = |year: &i32| YearDials {
        year: *year,
        dials: Key::all().map(dial_of).collect(),
    };
    ChosenRule {
        version: FIRST_VERSION,
        made_on: "NIFTY".to_string(),
        form: Form {
            shape: Shape::Height,
            kind: Kind::One,
        },
        commit: "26f8afb".to_string(),
        code_version: "1.12.0".to_string(),
        marks_sha256: Limits::PLAN.sha256(),
        marks_passed: true,
        inputs: Inputs {
            files: 1,
            bytes: 2,
            sha256: "00".to_string(),
            admin_sha256: "ad".to_string(),
        },
        bends_sha256: None,
        years: years.iter().map(of_year).collect(),
    }
}

pub const SPREAD_SHARE: f64 = 0.02;

fn spreads() -> Value {
    let mut cells = Vec::new();
    for group in Group::ALL {
        for (days, speed) in (3..).zip(Speed::ALL) {
            for reach in Reach::ALL {
                for in_the_money in [false, true] {
                    if in_the_money && reach == Reach::Beyond {
                        continue;
                    }
                    cells.push(json!({
                        "part": "made", "option": "both", "minute": "any",
                        "in_the_money": in_the_money, "group": group.name(),
                        "speed": speed.name(), "reach": reach.name(),
                        "days": days, "share_middle": SPREAD_SHARE,
                    }));
                }
            }
        }
    }
    let days = json!({"made": {"fast_falls": 2, "fast_rises": 3}});
    json!({"underlying": "NIFTY", "days": days, "cells": cells})
}

pub struct World {
    root: TempDir,
}

impl World {
    pub fn new() -> Self {
        let dates = dates_to(DAY);
        let world = Self::held(&dates, &dates[..dates.len() - 1]);
        let day = levels(DAY);
        write_chain(&world.candles(), &day);
        Made::of(&day).write_seconds(&world.archive());
        world
    }

    pub fn running(date: Date, expiry: Date) -> Self {
        let before = dates_between(EARLIEST, date.previous_day().unwrap());
        let is_past = |date: &&Date| match date.year() {
            2022 | 2023 => true,
            _ => (FIRST..SHUT_FROM).contains(*date),
        };
        let past: Vec<Date> = before.iter().filter(is_past).copied().collect();
        let world = Self::held(&before, &past);
        Made::of(&levels(date)).write_seconds_of((date, expiry), &world.archive());
        world
    }

    fn held(dates: &[Date], past: &[Date]) -> Self {
        let world = Self {
            root: tempfile::tempdir().unwrap(),
        };
        let candles = world.candles();
        for date in dates {
            let minutes = if *date < FIRST { 1 } else { WHOLE };
            let nifty = ("NIFTY", "NSE:NIFTY50-INDEX");
            write_index(&candles, nifty, *date, &levels(*date)[..=minutes]);
            let vix = ("INDIAVIX", "NSE:INDIAVIX-INDEX");
            write_index(&candles, vix, *date, &[VIX; WHOLE + 1][..=minutes]);
        }
        let days: Vec<(Date, Date)> = past.iter().map(|date| (*date, *date)).collect();
        let read = |date: &Date| Ok((past_rows(*date), Default::default()));
        add_days(&world.table(), &days, |_| false, 1, read).unwrap();
        rule(&[2025, 2026]).write(&world.rule()).unwrap();
        std::fs::write(world.spreads(), spreads().to_string()).unwrap();
        world
    }

    pub fn path(&self) -> &Path {
        self.root.path()
    }

    pub fn candles(&self) -> PathBuf {
        self.path().join("candles")
    }

    pub fn archive(&self) -> PathBuf {
        self.path().join("archive")
    }

    pub fn folder(&self) -> PathBuf {
        self.path().join("whatif")
    }

    pub fn table(&self) -> PathBuf {
        self.folder().join("minutes/NIFTY.parquet")
    }

    pub fn spreads(&self) -> PathBuf {
        self.folder().join("spreads.json")
    }

    pub fn rule(&self) -> PathBuf {
        self.folder().join("rule.json")
    }
}
