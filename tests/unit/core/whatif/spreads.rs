use super::*;
use crate::whatif::cut::cut;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::quotes::{Part, QuoteFrame, Quoted};
use crate::whatif::spot::Minutes;
use time::macros::date;

const HALF: f64 = 0.01;

struct Bench {
    day: Day,
    quotes: QuoteDay,
    timed: Timed,
}

fn bench(from: Date) -> Bench {
    let held = Held::of(Market {
        untraded_in: 0,
        ..Market::of(Truth::Moves, weekdays(from, 2))
    });
    let day = held.market.days()[0];
    let timed = Timed::of(day, &held.known()).unwrap();
    let index = held.market.index(day.date);
    let close = timed.hours.close;
    let quoted = |price: Option<i64>| {
        let paise = price.map(|paise| paise as f64);
        Quoted::of(
            paise.map(|paise| (paise * (1.0 - HALF)).round() as i64),
            paise.map(|paise| (paise * (1.0 + HALF)).round() as i64),
        )
    };
    let frames = held.market.frames(&day).into_iter().filter_map(|frame| {
        let end = frame.timestamp_ms / 1000 + 60;
        let frame = QuoteFrame {
            strikes: frame.strikes.iter().map(|k| *k as f64 / 100.0).collect(),
            calls: frame.calls.iter().map(|c| quoted(c.close())).collect(),
            puts: frame.puts.iter().map(|c| quoted(c.close())).collect(),
        };
        (end <= close).then_some((end, frame))
    });
    Bench {
        day,
        quotes: QuoteDay {
            minutes: Minutes::made([], index.within(0, close)),
            frames: frames.collect(),
            missed: Missed::new(),
        },
        timed,
    }
}

impl Bench {
    fn spreads(&self) -> SpreadsOfDay {
        spreads_of(self.day, &self.quotes, &self.timed)
    }

    fn end(&self, minute: u64) -> u64 {
        self.timed.hours.open + 60 * minute
    }

    fn only(mut self, minute: u64) -> Self {
        let end = self.end(minute);
        self.quotes.frames.retain(|held, _| *held == end);
        self
    }

    fn moved(mut self, minute: u64, by: f64) -> Self {
        let (before, end) = (self.end(minute - 1), self.end(minute));
        let from = self.quotes.minutes.at(before).unwrap();
        let held = self.quotes.minutes.within(0, u64::MAX);
        let closes: Vec<(u64, f64)> = held
            .map(|(second, price)| match second == end {
                true => (second, from * (1.0 + by)),
                false => (second, price),
            })
            .collect();
        self.quotes.minutes = Minutes::made([], closes);
        self
    }
}

const SEPTEMBER: Date = date!(2026 - 09 - 07);
const NOVEMBER: Date = date!(2026 - 11 - 09);

#[test]
fn every_two_sided_quote_stands_in_the_cell_of_its_distance_in_usual_moves() {
    let bench = bench(SEPTEMBER).only(200);
    let end = bench.end(200);
    let found = bench.spreads();
    assert_eq!((found.minutes, found.days_left), (1, 1));
    let frame = &bench.quotes.frames[&end];
    let moment = bench.timed.moment(&bench.quotes.minutes, end).unwrap();
    let read = cut(&frame.prices(None), moment).unwrap();
    for reach in Reach::ALL {
        for in_the_money in [false, true] {
            let expected = frame.strikes.iter().enumerate().filter(|(at, strike)| {
                let side = match (*strike < &read.forward) != in_the_money {
                    true => Side::Put,
                    false => Side::Call,
                };
                let away = (*strike / read.forward).ln().abs() / moment.tau.sqrt() / read.height;
                let there = match reach {
                    Reach::Half => away < 0.5,
                    Reach::One => (0.5..1.0).contains(&away),
                    Reach::Two => (1.0..2.0).contains(&away),
                    Reach::Beyond => away >= 2.0,
                };
                there && frame.of(side)[*at].mid().is_some()
            });
            let expected = expected.count();
            let held: Vec<&Spread> = found
                .spreads
                .iter()
                .filter(|s| s.place.reach == reach && s.place.in_the_money == in_the_money)
                .collect();
            assert!(expected > 0, "{reach:?}");
            assert_eq!(held.len(), expected, "{reach:?} {in_the_money}");
            assert!(held.iter().all(|s| s.place.group == Group::OneLeft));
        }
    }
    let dear = found.spreads.iter().filter(|s| s.rupees > 1.0);
    for spread in dear {
        assert!((spread.share - 0.02).abs() < 0.001, "{spread:?}");
    }
}

#[test]
fn a_one_sided_a_crossed_and_an_empty_quote_count_in_no_cell_but_are_counted() {
    let clean = bench(SEPTEMBER).only(200).spreads();
    let mut spoilt = bench(SEPTEMBER).only(200);
    spoilt.quotes.missed = Missed::from([("frame_refused".to_string(), 3)]);
    let end = spoilt.end(200);
    let frame = spoilt.quotes.frames.get_mut(&end).unwrap();
    let last = frame.strikes.len() - 1;
    frame.calls[0] = Quoted::Empty;
    frame.puts[last] = Quoted::OneSided;
    frame.calls[1] = Quoted::Crossed;
    let found = spoilt.spreads();
    assert_eq!(found.uncounted["frame_refused"], 3);
    assert_eq!(found.spreads.len() + 3, clean.spreads.len());
    let more = |name: &str| {
        let of = |held: &SpreadsOfDay| held.uncounted.get(name).copied().unwrap_or(0);
        of(&found) - of(&clean)
    };
    assert_eq!(
        (
            more("quote_empty"),
            more("quote_one_sided"),
            more("quote_crossed")
        ),
        (1, 1, 1)
    );
}

#[test]
fn the_speed_is_the_last_minute_s_move_against_the_usual_one() {
    let speed = |by: f64| {
        let found = bench(SEPTEMBER).only(200).moved(200, by).spreads();
        let speeds: std::collections::BTreeSet<Speed> = found
            .spreads
            .iter()
            .map(|spread| spread.place.speed)
            .collect();
        assert_eq!(speeds.len(), 1, "{speeds:?}");
        speeds.into_iter().next().unwrap()
    };
    assert_eq!(speed(0.000_1), Speed::Usual);
    assert_eq!(speed(-0.000_65), Speed::Quick);
    assert_eq!(speed(0.002), Speed::Fast);
}

#[test]
fn the_minutes_are_counted_from_09_20_to_the_close() {
    let found = bench(SEPTEMBER).spreads();
    assert_eq!(
        found.uncounted.keys().find(|key| key.starts_with("minute")),
        None
    );
    assert_eq!(found.minutes, 360 - 4);
}

#[test]
fn fast_days_are_counted_with_0_or_1_day_left() {
    let day = |days_left, falls, rises| SpreadsOfDay {
        date: SEPTEMBER,
        days_left,
        largest: [falls, rises],
        minutes: 1,
        spreads: Vec::new(),
        uncounted: Missed::new(),
    };
    let days = [
        day(0, 0.008, 0.001),
        day(1, 0.007, 0.0076),
        day(1, 0.0074, 0.012),
        day(2, 0.02, 0.02),
    ];
    let made = &spreads_json(&days)["days"]["made"];
    let counts = ["days", "days_with_0_or_1_left", "fast_falls", "fast_rises"];
    let counts = counts.map(|name| made[name].as_u64().unwrap());
    assert_eq!(counts, [4, 3, 1, 2]);
}

#[test]
fn a_minute_knows_nothing_of_the_minutes_after_it() {
    let clean = bench(SEPTEMBER).only(200).spreads();
    let later = bench(SEPTEMBER).only(200).moved(201, 0.01).spreads();
    assert_eq!(later.spreads, clean.spreads);
    let before = bench(SEPTEMBER).only(200).moved(200, 0.01).spreads();
    assert_ne!(before.spreads, clean.spreads);
}

#[test]
fn a_minute_without_the_one_before_it_has_no_speed_and_is_left_out() {
    let mut bench = bench(SEPTEMBER).only(200);
    let gone = bench.end(199);
    let held = bench.quotes.minutes.within(0, u64::MAX);
    let closes: Vec<(u64, f64)> = held.filter(|(second, _)| *second != gone).collect();
    bench.quotes.minutes = Minutes::made([], closes);
    let found = bench.spreads();
    assert!(found.spreads.is_empty());
    assert_eq!(found.uncounted.get("minute_no_index"), Some(&1));
}

#[test]
fn the_made_months_and_the_checked_ones_are_told_apart_with_their_days() {
    let days = [bench(SEPTEMBER).spreads(), bench(NOVEMBER).spreads()];
    let report = spreads_json(&days);
    for part in Part::ALL {
        assert_eq!(report["days"][part.name()]["days"], 1);
        assert!(report["days"][part.name()]["fast_falls"].is_u64());
    }
    let cells = report["cells"].as_array().unwrap();
    assert!(cells.iter().all(|cell| cell["days"] == 1));
    let in_part = |part: Part| cells.iter().filter(move |cell| cell["part"] == part.name());
    assert!(in_part(Part::Made).count() >= 8 && in_part(Part::Checked).count() >= 8);
    let near = in_part(Part::Made)
        .find(|cell| cell["reach"] == "to_half" && cell["in_the_money"] == false)
        .unwrap();
    assert_eq!(
        (&near["option"], &near["minute"]),
        (&json!("both"), &json!("any"))
    );
    assert!((near["share_middle"].as_f64().unwrap() - 0.02).abs() < 0.001);
    assert!(near["rupees_middle"].as_f64().unwrap() > 0.5);
    let text = spreads_csv(&days);
    assert_eq!(text.lines().count(), 1 + cells.len());
    assert!(text.starts_with(
        "part,in_the_money,option,minute,group,speed,reach,days,quotes,share_middle,share_mean,share_90,\
         rupees_middle,rupees_mean,rupees_90\nmade,"
    ));
}

#[test]
fn puts_and_calls_in_falling_and_rising_minutes_stand_in_rows_of_their_own() {
    let widened = |by: f64, puts: f64| {
        let mut bench = bench(SEPTEMBER).only(200).moved(200, by);
        let end = bench.end(200);
        for quoted in &mut bench.quotes.frames.get_mut(&end).unwrap().puts {
            if let Quoted::Both { bid, ask } = quoted {
                let mid = (*bid + *ask) / 2.0;
                (*bid, *ask) = (mid * (1.0 - puts * HALF), mid * (1.0 + puts * HALF));
            }
        }
        bench.spreads()
    };
    let report = spreads_json(&[widened(-0.000_1, 4.0), widened(0.000_1, 2.0)]);
    let cells = report["cells"].as_array().unwrap();
    let row = |option: &str, minute: &str| {
        let mut found = cells.iter().filter(|cell| {
            (&cell["reach"], &cell["in_the_money"]) == (&json!("to_1"), &json!(false))
                && (&cell["option"], &cell["minute"]) == (&json!(option), &json!(minute))
        });
        found.next().unwrap()
    };
    for (option, minute, share) in [
        ("put", "fall", 0.08),
        ("put", "rise", 0.04),
        ("call", "fall", 0.02),
        ("call", "rise", 0.02),
    ] {
        let found = row(option, minute);
        let middle = found["share_middle"].as_f64().unwrap();
        assert!(
            (middle / share - 1.0).abs() < 0.05,
            "{option} {minute} {middle}"
        );
        assert_eq!(found["days"], 1);
    }
    let quotes = |option, minute| row(option, minute)["quotes"].as_u64().unwrap();
    let apart = ["put", "call"].map(|option| quotes(option, "fall") + quotes(option, "rise"));
    assert_eq!(apart[0] + apart[1], quotes("both", "any"));
    assert!(apart[0] > 0 && apart[1] > 0);
}
