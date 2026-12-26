use super::*;
use crate::whatif::clock::LeastDays;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use time::macros::date;

fn two_days() -> Held {
    let truth = Truth::Height {
        fall: 1.4,
        rise: 0.8,
    };
    Held::of(Market::of(truth, weekdays(date!(2023 - 03 - 01), 4)))
}

fn read(held: &Held, at: usize) -> Judged {
    let day = held.market.days()[at];
    Judged::read(day, &held.market.frames(&day), &held.known()).unwrap()
}

const ONE_START: u64 = 100_000;
const OUTSIDE: &str = "contract_outside_the_smile";
const UNTRADED: &str = "contract_not_traded_at_the_end";

fn names(missed: &Missed) -> Vec<&str> {
    missed.keys().map(String::as_str).collect()
}

struct Seen {
    start: u64,
    key: Key,
    makes: bool,
    contracts: usize,
    furthest: f64,
}

fn seen(judged: &Judged, every: u64) -> (Vec<Seen>, Missed) {
    let (mut pairs, mut missed) = (Vec::new(), Missed::new());
    judged.each_pair(every, &mut missed, |pair| {
        let end = pair.key.after.end(pair.start, judged.hours.close).unwrap();
        assert_eq!(pair.minutes, (end - pair.start) as f64 / 60.0);
        pairs.push(Seen {
            start: pair.start,
            key: pair.key,
            makes: pair.makes,
            contracts: pair.contracts.len(),
            furthest: pair
                .contracts
                .iter()
                .map(|contract| contract.distance)
                .fold(0.0, f64::max),
        });
    });
    (pairs, missed)
}

#[test]
fn a_session_of_an_hour_or_two_is_no_day_to_judge() {
    let held = two_days();
    let day = held.market.days()[0];
    let frames = held.market.frames(&day);
    let judged = |frames: &[ChainFrame]| Judged::read(day, frames, &held.known()).map(|_| ());
    assert_eq!(judged(&frames[..188]), Ok(()));
    assert_eq!(judged(&frames[..187]), Err(NoDay::ShortSession));
    assert_eq!(judged(&frames[270..330]), Err(NoDay::ShortSession));
}

#[test]
fn the_starts_are_five_minutes_apart_from_09_20_and_each_is_followed_to_the_close() {
    let held = two_days();
    let judged = read(&held, 0);
    let (pairs, missed) = seen(&judged, 300);
    let open = judged.hours.open;
    assert_eq!(pairs[0].start, open + 300);
    let to_close: Vec<u64> = pairs
        .iter()
        .filter(|pair| pair.key.after == After::Close)
        .map(|pair| (pair.start - open) / 300)
        .collect();
    assert_eq!(to_close, (1..75).collect::<Vec<u64>>());
    let hours: Vec<u64> = pairs
        .iter()
        .filter(|pair| pair.key.after == After::Sixty)
        .map(|pair| pair.start)
        .collect();
    assert_eq!(hours.last(), Some(&(judged.hours.close - 3_600)));
    assert_eq!(names(&missed), [UNTRADED, OUTSIDE]);
    assert!(pairs.iter().all(|pair| pair.key.group == Group::OneLeft));
    assert!(pairs.iter().all(|pair| pair.key.way == Way::Fall));
    assert!(pairs.iter().all(|pair| pair.makes && pair.contracts > 5));
    assert!(pairs.iter().any(|pair| pair.furthest > 0.02));
}

#[test]
fn the_last_thirty_minutes_of_an_expiry_day_make_no_dial_but_are_judged() {
    let held = two_days();
    let judged = read(&held, 1);
    let (pairs, _) = seen(&judged, 300);
    let window = judged.hours.close - 1_800;
    for pair in &pairs {
        let end = pair.key.after.end(pair.start, judged.hours.close).unwrap();
        assert_eq!(pair.makes, end < window, "{}", pair.start);
        let last_hour = pair.start >= judged.hours.close - 3_600;
        assert_eq!(pair.key.group == Group::LastHour, last_hour);
    }
    let late = |pair: &&Seen| pair.start >= window && pair.contracts > 0;
    assert!(pairs.iter().filter(late).count() > 5);
}

#[test]
fn a_contract_is_judged_only_if_it_traded_at_both_ends_and_lies_out_of_the_money_at_the_start() {
    let held = two_days();
    let day = held.market.days()[0];
    let mut frames = held.market.frames(&day);
    let strike = |judged: &Judged, every: u64| {
        let (mut found, mut missed) = (0, Missed::new());
        judged.each_pair(every, &mut missed, |pair| {
            for contract in &pair.contracts {
                let index = judged.minutes.at(pair.start).unwrap();
                if (contract.strike - index).abs() > 1.0 {
                    assert_eq!(contract.side == Side::Put, contract.strike < index);
                }
                let put = contract.side == Side::Put && contract.strike == 24_900.0;
                found += usize::from(put);
            }
        });
        (found, missed[UNTRADED])
    };
    let known = held.known();
    for frame in &mut frames {
        frame.puts[14].volume = 10;
    }
    let read = |frames: &[ChainFrame]| Judged::read(day, frames, &known).unwrap();
    assert!(strike(&read(&frames), 3_600).0 > 3);
    let (_, untraded) = strike(&read(&frames), ONE_START);
    for frame in frames.iter_mut().skip(5) {
        frame.puts[14].volume = 0;
    }
    assert_eq!(strike(&read(&frames), 3_600).0, 0);
    let ends = After::ALL.len() as u64;
    assert_eq!(strike(&read(&frames), ONE_START), (0, untraded + ends));
}

#[test]
fn an_option_that_did_not_trade_at_the_start_is_not_judged_though_it_trades_later() {
    let held = two_days();
    let day = held.market.days()[0];
    let mut frames = held.market.frames(&day);
    let judged = |frames: &[ChainFrame]| {
        let judged = Judged::read(day, frames, &held.known()).unwrap();
        let mut found = 0;
        judged.each_pair(ONE_START, &mut Missed::new(), |pair| {
            let there = |contract: &&Contract| contract.strike == 24_900.0;
            found += pair.contracts.iter().filter(there).count();
        });
        found
    };
    for frame in &mut frames {
        frame.puts[14].volume = 10;
    }
    assert_eq!(judged(&frames), After::ALL.len());
    frames[4].puts[14].volume = 0;
    assert_eq!(judged(&frames), 0);
}

#[test]
fn an_index_minute_missing_from_the_last_half_hour_leaves_what_follows_it_out_by_name() {
    let held = two_days();
    let day = held.market.days()[1];
    let missed = |gone: Option<u64>| {
        let mut frames = held.market.frames(&day);
        let open = frames[0].timestamp_ms;
        let index = |frame: &mut ChainFrame| frame.spot.flags = 0;
        let gone = gone.map(|minute| open + (minute - 1) * 60_000);
        let hit = frames.iter_mut().filter(|f| Some(f.timestamp_ms) == gone);
        hit.for_each(index);
        let judged = Judged::read(day, &frames, &held.known()).unwrap();
        let (pairs, missed) = seen(&judged, 300);
        let count = |reason: &str| missed.get(reason).copied().unwrap_or(0);
        (pairs, count("start_no_index"), count("end_no_index"))
    };
    let (whole, starts, ends) = missed(None);
    assert_eq!((starts, ends), (0, 0));
    let (held, starts, ends) = missed(Some(353));
    assert_eq!(starts, 4, "15:10, 15:15, 15:20 and 15:25");
    assert!(ends as usize > whole.len() / 6 - 10, "{ends}");
    let after = |pair: &&Seen| pair.key.after == After::Close;
    assert!(whole.iter().any(|pair| after(&pair)));
    assert!(!held.iter().any(|pair| after(&pair)), "none settles");
}

#[test]
fn an_option_is_found_by_its_strike_when_the_list_changes_within_a_quoted_day() {
    let held = two_days();
    let day = held.market.days()[0];
    let then = held.market.frames(&day);
    let closes = |frame: &ChainFrame| frame.timestamp_ms / 1000 + 60;
    let shifted = |frame: &ChainFrame| {
        let mut prices = Prices::traded(frame);
        prices.strikes.drain(..3);
        prices.calls.drain(..3);
        prices.puts.drain(..3);
        prices
    };
    let noon = held.market.index(day.date).within(0, u64::MAX).nth(200);
    let (noon, _) = noon.unwrap();
    let chain = then.iter().map(|frame| match closes(frame) > noon {
        true => (closes(frame), shifted(frame)),
        false => (closes(frame), Prices::traded(frame)),
    });
    let minutes = Minutes::of_chain(&then);
    let judged = Judged::of(day, minutes, chain.collect(), &held.known()).unwrap();
    let mut across = 0;
    judged.each_pair(3_600, &mut Missed::new(), |pair| {
        let end = pair.key.after.end(pair.start, judged.hours.close).unwrap();
        let frame = then.iter().find(|frame| closes(frame) == end).unwrap();
        for contract in &pair.contracts {
            let paise = (contract.strike * 100.0) as i64;
            let at = frame.strikes.iter().position(|strike| *strike == paise);
            let cell = match contract.side {
                Side::Call => frame.calls[at.unwrap()],
                Side::Put => frame.puts[at.unwrap()],
            };
            assert_eq!(contract.real, cell.close as f64 / 100.0, "{contract:?}");
            across += usize::from(pair.start <= noon && noon < end);
        }
    });
    assert!(across > 20, "{across}");
    let mut missed = Missed::new();
    judged.each_pair(3_600, &mut missed, |_| {});
    assert!(missed["contract_not_listed_at_the_end"] > 0, "{missed:?}");
}

#[test]
fn a_minute_that_is_not_held_is_missed_by_name() {
    let held = two_days();
    let day = held.market.days()[0];
    let mut frames = held.market.frames(&day);
    frames.remove(4);
    let judged = Judged::read(day, &frames, &held.known()).unwrap();
    let (pairs, missed) = seen(&judged, 300);
    assert_eq!(pairs[0].start, judged.hours.open + 600);
    assert_eq!(names(&missed), [UNTRADED, OUTSIDE, "start_no_frame"]);
    assert_eq!(missed["start_no_frame"], 1);
}

#[test]
fn a_day_without_a_rate_an_evening_or_a_clock_says_which() {
    let held = two_days();
    let day = held.market.days()[0];
    let frames = held.market.frames(&day);
    let read = |known: Known<'_>| Judged::read(day, &frames, &known).err();
    assert_eq!(
        read(Known {
            rates: &[],
            ..held.known()
        }),
        Some(NoDay::NoRate)
    );
    let nothing = BTreeMap::new();
    assert_eq!(
        read(Known {
            evenings: &nothing,
            ..held.known()
        }),
        Some(NoDay::NoVix)
    );
    let short = Past::new(Vec::new(), LeastDays::PLAN);
    assert_eq!(
        read(Known {
            past: &short,
            ..held.known()
        }),
        Some(NoDay::Clock(NoClock::FewDays))
    );
    assert_eq!(
        read(Known {
            sessions: &[],
            ..held.known()
        }),
        Some(NoDay::NoSession)
    );
}

#[test]
fn an_expiry_day_of_the_auction_months_is_judged_to_the_index_s_last_minute_with_life_left() {
    let truth = Truth::Moves;
    let held = Held::of(Market::of(truth, weekdays(date!(2026 - 08 - 10), 2)));
    let judged = read(&held, 1);
    assert_eq!(judged.day.days_left, 0);
    let (open, close) = (judged.hours.open, judged.hours.close);
    assert_eq!(close - open, 360 * 60);
    assert_eq!(judged.clock().settles(), close + 900);
    let (mut alive, mut missed) = (0, Missed::new());
    judged.each_pair(300, &mut missed, |pair| {
        let last_hour = pair.start >= close + 900 - 3_600;
        assert_eq!(pair.key.group == Group::LastHour, last_hour);
        if pair.key.after == After::Close {
            assert!(!pair.ahead.is_settled() && !pair.makes);
            alive += 1;
        }
    });
    let few = missed.get("start_few_strikes").copied().unwrap_or(0);
    assert!(few <= 1, "{missed:?}");
    assert_eq!(alive + few, 71);
}
