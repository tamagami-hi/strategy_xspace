use super::*;
use crate::check::REFUSED;
use crate::check_whatif::tests::{Place, passing, ran, small, what_if};
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::candles::calendar::index_days;
use ssp_core::whatif::past::{PastMinute, Smile};
use ssp_core::whatif::past_file::add_days;
use std::fs;
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Weekday};

const DAY: Date = date!(2021 - 01 - 06);
const MADE: usize = 140;

pub(crate) fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for held in fs::read_dir(from).unwrap() {
        let held = held.unwrap();
        let to = to.join(held.file_name());
        match held.file_type().unwrap().is_dir() {
            true => copy(&held.path(), &to),
            false => fs::copy(held.path(), to).map(|_| ()).unwrap(),
        }
    }
}

fn made_dates() -> Vec<Date> {
    let first = index_days(&what_if(), "NIFTY").unwrap().days[0].date;
    let earlier = std::iter::successors(first.previous_day(), |date| date.previous_day());
    let week_day = |date: &Date| !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday);
    let mut dates: Vec<Date> = earlier.filter(week_day).take(MADE).collect();
    dates.reverse();
    dates
}

fn rows(date: Date, seed: usize) -> Vec<PastMinute> {
    let after = std::iter::successors(Some(date), |date| date.next_day());
    let week: Vec<Date> = after.take(7).collect();
    let thursday = week
        .iter()
        .position(|date| date.weekday() == Weekday::Thursday);
    let expiry = week[thursday.unwrap()];
    let days = week[..thursday.unwrap()].iter();
    let shut = days.clone().filter(|date| {
        let day = date.weekday();
        day == Weekday::Saturday || day == Weekday::Sunday
    });
    let days_left = days.count() - shut.count();
    let (mut level, mut drawn) = (1_400_000.0_f64, seed as u64 * 7_919 + 13);
    let of = |at: usize| {
        drawn = drawn
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695);
        let step = (drawn >> 40) as f64 / f64::from(1_u32 << 24) - 0.5;
        level *= 1.0 + 0.0015 * step;
        let left = days_left as f64 + (375 - at) as f64 / 375.0;
        let smile = Smile {
            height_left: 0.14 * (left / 252.0).sqrt(),
            tilt: -0.07,
            bend: None,
        };
        PastMinute {
            date,
            minute: 555 + at as u16,
            expiry,
            days_left: days_left as u16,
            spot_paise: Some(level as i64),
            vix_x100: Some(1_400),
            smile: (at > 0 && left > 0.0 && at.is_multiple_of(5)).then_some(smile),
            gap: Some(0.0),
        }
    };
    (0..=375).map(of).collect()
}

pub(crate) struct Ready {
    pub(crate) place: Place,
}

impl Ready {
    pub(crate) fn new() -> Self {
        let place = Place::new();
        passing(&place);
        copy(&what_if(), &place.path("candles"));
        let dates = made_dates();
        for date in &dates {
            let folder = format!("candles/1MIN/INDEX/NSE/NIFTY/{}", date.year());
            fs::create_dir_all(place.path(&folder)).unwrap();
            fs::write(place.path(&folder).join(format!("{date}.bin.zst")), b"").unwrap();
        }
        let days: Vec<(Date, usize)> = dates.into_iter().zip(0..).collect();
        let named: Vec<(Date, (Date, usize))> = days.into_iter().map(|day| (day.0, day)).collect();
        let read = |day: &(Date, usize)| Ok((rows(day.0, day.1), Default::default()));
        let path = place.path("past.parquet");
        add_days(&path, &named, |_| false, 1, read).unwrap();
        Self { place }
    }

    fn asks(&self, out: &str, day: Date, threads: usize) -> RedrawArgs {
        RedrawArgs {
            folders: Folders {
                candles: self.place.path("candles"),
                ..self.place.folders(out, threads)
            },
            past: self.place.path("past.parquet"),
            rule: self.place.path("chosen/rule.json"),
            day,
            minutes: vec![time!(10:15), time!(09:14), time!(14:00)],
            archive: None,
            recent: None,
            paths: Some(60),
            seed: 1,
        }
    }
}

#[test]
fn a_day_is_drawn_at_each_minute_asked_for_and_a_minute_outside_it_is_named() {
    let ready = Ready::new();
    let asked = ready.asks("one", DAY, 1);
    let (code, said) = redrawn(&asked, &small()).unwrap();
    assert_eq!(code, 0, "{said}");
    assert_eq!(said["drawn"], json!(["10-15", "14-00"]));
    let refused = said["refused"]["09-14"].as_str().unwrap();
    assert!(refused.contains("no minute of the session"), "{refused}");
    let listed = ["10-15.json", "10-15.txt", "14-00.json", "14-00.txt"];
    assert_eq!(ready.place.listed("one"), listed);
    let report = ready.place.json("one/10-15.json");
    assert_eq!(report["status"], json!("not tested yet"));
    let named = [&report["day"], &report["minute"], &report["paths"]];
    assert_eq!(named, [&json!("2021-01-06"), &json!("10:15"), &json!(60)]);
    assert_eq!(report["underlying"], json!("NIFTY"));
    assert!(report["past_days_alike"].as_u64().unwrap() > 20);
    assert_eq!(report["options"].as_array().unwrap().len(), 6);
    let past = ssp_core::whatif::lock::sha256_hex(&fs::read(&asked.past).unwrap());
    assert_eq!(report["past_sha256"], json!(past));
    let text = fs::read_to_string(ready.place.path("one/14-00.txt")).unwrap();
    assert!(
        text.starts_with("2021-01-06 at 14:00, not tested yet."),
        "{text}"
    );
    let many = Least {
        past_days: 1_000,
        ..small()
    };
    let few = redrawn(&ready.asks("few", DAY, 1), &many).unwrap_err();
    assert!(few.contains("past days are like it"), "{few}");
    let three = ready.asks("three", DAY, 3);
    assert_eq!(ran(&WhatIfArgs::Redraw(three)).0, 0);
    for name in listed {
        let read = |folder: &str| fs::read(ready.place.path(folder).join(name)).unwrap();
        assert!(read("one") == read("three"), "{name}");
    }
}

#[test]
fn a_shut_day_or_one_without_its_evening_is_never_drawn() {
    let ready = Ready::new();
    let refuses = |asked: RedrawArgs| {
        let out = asked.folders.out.clone();
        let (code, said) = ran(&WhatIfArgs::Redraw(asked));
        assert_eq!((code, said), (REFUSED, Value::Null));
        assert!(!out.exists());
    };
    refuses(ready.asks("shut", date!(2024 - 06 - 04), 1));
    refuses(ready.asks("december", date!(2026 - 12 - 24), 1));
    let recent = ready.place.path("recent");
    fs::create_dir(&recent).unwrap();
    refuses(RedrawArgs {
        recent: Some(recent),
        ..ready.asks("evening", DAY, 1)
    });
    refuses(RedrawArgs {
        minutes: vec![time!(09:14)],
        ..ready.asks("no_minute", DAY, 1)
    });
}
