use super::*;
use crate::live::desk::Reader;
use crate::live::hours::Today;
use crate::live::hours::tests::monday;
use crate::live::lists::tests::{leg_token, nfo, nse};
use crate::live::settings::LiveSetup;
use crate::live::standing::{Standing, State};
use serde_json::json;
use ssp_core::live::quotes::Quote;

const STEP: i64 = 5_000;
const NIFTY: u32 = 256_265;
const VIX: u32 = 264_969;

fn named(name: &str) -> Underlying {
    Underlying::from_name(name).unwrap()
}

fn strikes(from: i64, count: i64) -> Vec<i64> {
    (0..count).map(|at| from + at * STEP).collect()
}

fn book(nfo: &str) -> (Arc<Live>, Book) {
    let live = Arc::new(Live::of(&LiveSetup::from_lookup(|_| None), None));
    live.begin(Today::Session(monday()));
    live.stand(Standing {
        state: State::Live,
        ..Standing::UNKNOWN
    });
    let read = |list, text: &str| Lists::read(list, text.as_bytes()).unwrap();
    let lists = read("NSE", &nse()).with(read("NFO", nfo));
    let hours = [named("NIFTY"), named("BANKNIFTY")].map(|index| (index, monday()));
    let book = Book::of(live.clone(), lists, hours.into());
    (live, book)
}

fn heard(token: u32, last: i64, close: i64, at: u64) -> Heard {
    Heard::Index {
        token,
        last,
        close,
        at,
    }
}

fn hear(book: &mut Book, last: i64, close: i64, second: u64) -> Told {
    book.hear(heard(NIFTY, last, close, second), second)
}

fn leg(side: usize, last: i64, volume: u64, at: u64) -> Heard {
    Heard::Leg {
        token: leg_token(2_450_000, side),
        last,
        volume,
        at,
    }
}

fn at(seconds: i64) -> u64 {
    (unix(monday().open) as i64 + seconds) as u64
}

#[test]
fn until_an_index_is_turned_on_only_the_indices_are_asked_for() {
    let (live, mut book) = book(&nfo(&strikes(2_300_000, 200)));
    assert_eq!(book.tokens(), [NIFTY, VIX]);
    assert_eq!(hear(&mut book, 2_800_000, 0, at(-100)), Told::Price);
    book.keep_what_is_turned_on(at(-99));
    assert_eq!(book.asks(), Asks::default());
    assert!(!book.has_legs());
    live.turn_on(named("NIFTY")).unwrap();
    book.keep_what_is_turned_on(at(-98));
    let asks = book.asks();
    assert_eq!((asks.subscribe.len(), asks.unsubscribe.len()), (202, 0));
    assert!(
        asks.subscribe
            .contains(&leg_token(2_800_000 - 50 * STEP, 0))
    );
    assert!(
        asks.subscribe
            .contains(&leg_token(2_800_000 + 50 * STEP, 1))
    );
    assert_eq!(book.tokens().len(), 204);
    assert!(book.has_legs());
    assert_eq!(book.asks(), Asks::default());
}

#[test]
fn before_the_first_price_the_money_is_the_close_before_and_then_the_strikes_follow() {
    let (live, mut book) = book(&nfo(&strikes(2_300_000, 200)));
    live.turn_on(named("NIFTY")).unwrap();
    book.keep_what_is_turned_on(at(-100));
    assert_eq!(book.asks(), Asks::default());
    hear(&mut book, 0, 2_800_000, at(-99));
    assert_eq!(book.asks().subscribe.len(), 202);
    hear(&mut book, 2_800_000 + 9 * STEP, 2_800_000, at(1));
    assert_eq!(book.asks(), Asks::default());
    hear(&mut book, 2_800_000 + 10 * STEP, 2_800_000, at(2));
    let asks = book.asks();
    assert_eq!((asks.subscribe.len(), asks.unsubscribe.len()), (20, 0));
}

fn a_minute(told: impl Fn(u64) -> Vec<Heard>) -> (Arc<Live>, Book, Vec<Told>) {
    let (live, mut book) = book(&nfo(&[2_450_000]));
    live.turn_on(named("NIFTY")).unwrap();
    book.keep_what_is_turned_on(at(-20));
    let mut said = Vec::new();
    for second in -10..=60 {
        for heard in told(at(second)) {
            said.push(book.hear(heard, at(second)));
        }
        book.turn(at(second));
    }
    (live, book, said)
}

#[test]
fn a_minute_of_an_index_that_is_on_is_handed_over_with_its_legs() {
    let (live, mut book, said) = a_minute(|now| {
        vec![
            heard(VIX, 1_250, 1_240, now),
            heard(NIFTY, 2_451_000, 1, now),
            leg(0, 9_000, 75, now),
            leg(1, 8_000, 0, now),
        ]
    });
    assert_eq!(
        said[..4],
        [Told::Price, Told::Nothing, Told::Price, Told::Price]
    );
    assert_eq!(
        said[4..8],
        [Told::Nothing, Told::Nothing, Told::Price, Told::Price]
    );
    let (of, minutes) = live.handed(named("NIFTY")).unwrap();
    assert_eq!(of.expiry.to_string(), "2026-12-29");
    assert_eq!(minutes.len(), 1);
    let minute = &minutes[0];
    assert_eq!((minute.index, minute.vix), (Some(2_451_000), Some(1_250)));
    assert_eq!(minute.calls, [Some(9_000)]);
    assert_eq!(minute.puts, [None]);
    let (from, quotes) = live.quotes(named("NIFTY")).unwrap();
    assert_eq!((from, quotes.second), (From::Line, at(61)));
    assert_eq!((quotes.index, quotes.vix), (Some(2_451_000), Some(1_250)));
    let quote = |last| {
        let heard = Some(at(60));
        Some(Quote { last, heard })
    };
    assert_eq!(
        quotes.strikes,
        [(2_450_000, [quote(Some(9_000)), quote(None)])],
        "what has not traded today has no price of today"
    );
    assert!(live.handed(named("NIFTY")).is_none());
    let stranger = heard(77, 1, 1, at(61));
    assert_eq!(book.hear(stranger, at(61)), Told::Nothing);
}

#[test]
fn an_index_whose_options_say_nothing_hands_over_nothing_and_is_no_price() {
    let (live, book, said) = a_minute(|now| vec![heard(NIFTY, 2_451_000, 1, now)]);
    assert!(live.handed(named("NIFTY")).is_none());
    assert!(book.has_legs());
    assert!(said.iter().all(|told| *told == Told::Nothing));
}

#[test]
fn a_feed_that_repeats_an_old_time_hands_over_nothing_and_is_no_price() {
    let frozen = at(-30);
    let (live, _, said) = a_minute(|_| {
        vec![
            heard(NIFTY, 2_451_000, 1, frozen),
            leg(0, 9_000, 75, frozen),
            leg(1, 8_000, 75, frozen),
        ]
    });
    assert!(live.handed(named("NIFTY")).is_none());
    assert!(said.iter().all(|told| *told == Told::Old));
}

#[test]
fn a_packet_counts_as_heard_from_ten_seconds_ago_to_five_ahead() {
    let (_, mut book) = book(&nfo(&[2_450_000]));
    let now = at(100);
    let given = [
        (now - 11, Told::Old),
        (now - 10, Told::Price),
        (now + 5, Told::Price),
        (now + 6, Told::Old),
        (0, Told::Old),
    ];
    for (of, expected) in given {
        assert_eq!(book.hear(heard(NIFTY, 5, 5, of), now), expected, "{of}");
    }
}

#[test]
fn yesterdays_prices_place_the_strikes_and_are_no_price_of_today() {
    let yesterday = at(-86_400);
    let (live, book, _) = a_minute(|now| {
        let (index_at, legs_at) = match now < at(0) {
            true => (yesterday, yesterday),
            false => (now, now),
        };
        let mut told = vec![heard(NIFTY, 2_451_000, 1, index_at)];
        let volume = if now < at(0) { 9_999 } else { 75 };
        told.push(leg(0, 9_000, volume, legs_at));
        if now < at(0) {
            told.extend([
                leg(1, 8_000, 9_999, yesterday),
                heard(VIX, 1_250, 1, yesterday),
            ]);
        }
        told
    });
    assert!(book.has_legs());
    assert!(live.handed(named("NIFTY")).is_none());
    let kept = &book.kept[&named("NIFTY")];
    assert_eq!(
        (book.vix, kept.keeper.newest().unwrap().closes.vix),
        (None, None)
    );
    let (live, _, _) = a_minute(|now| {
        let legs_at = if now < at(0) { yesterday } else { now };
        vec![
            heard(NIFTY, 2_451_000, 1, now),
            leg(0, 9_000, 9_999, legs_at),
            leg(1, 8_000, 9_999, yesterday),
        ]
    });
    let (_, minutes) = live.handed(named("NIFTY")).unwrap();
    assert_eq!(minutes[0].calls, [Some(9_000)]);
    assert_eq!(minutes[0].puts, [None]);
}

#[test]
fn an_index_that_the_lists_do_not_name_and_one_too_wide_are_refused_by_name() {
    let (live, mut book) = book(&nfo(&strikes(2_300_000, 200)));
    live.turn_on(named("BANKNIFTY")).unwrap();
    book.keep_what_is_turned_on(at(1));
    book.keep_what_is_turned_on(at(2));
    let warnings = |live: &Live| live.view(Reader::Admin, monday().open)["warnings"].clone();
    let refused = json!([{"name": "not_listed", "of": "BANKNIFTY"}]);
    assert_eq!(warnings(&live), refused);
    let (listed, held) = (strikes(100_000, 3_000), Around::default());
    let pair = |strike: &i64| (*strike, [Some(*strike as u32), Some(*strike as u32 + 1)]);
    let mut other = Kept {
        listed: Listed {
            index: 1,
            expiry: monday().date,
            strikes: listed.iter().map(pair).collect(),
        },
        around: held,
        keeper: Keeper::of(DayOf {
            underlying: named("FINNIFTY"),
            date: monday().date,
            expiry: monday().date,
            open: at(0),
            close: at(600),
        }),
    };
    for at in (50..2_950).step_by(100).take(14) {
        let money = listed[at];
        other
            .around
            .follow(&other.listed.strikes, money, 5_000)
            .unwrap();
    }
    assert_eq!(
        instruments(&other.listed.strikes, other.around.held()),
        2_802
    );
    book.kept.insert(named("FINNIFTY"), other);
    live.turn_on(named("NIFTY")).unwrap();
    hear(&mut book, 2_800_000, 0, at(3));
    book.keep_what_is_turned_on(at(4));
    assert_eq!(book.asks(), Asks::default());
    let names = warnings(&live);
    let too_many = json!({"name": "too_many_instruments", "of": "NIFTY"});
    assert!(names.as_array().unwrap().contains(&too_many), "{names}");
}

#[test]
fn the_vix_that_was_heard_before_is_known_to_an_index_turned_on_later() {
    let (live, mut book) = book(&nfo(&[2_450_000]));
    book.hear(heard(VIX, 1_250, 0, at(-30)), at(-30));
    live.turn_on(named("NIFTY")).unwrap();
    book.keep_what_is_turned_on(at(-20));
    for second in -10..=60 {
        hear(&mut book, 2_451_000, 0, at(second));
        book.hear(leg(0, 9_000, 75, at(second)), at(second));
        book.hear(leg(1, 8_000, 75, at(second)), at(second));
        book.turn(at(second));
    }
    let (_, minutes) = live.handed(named("NIFTY")).unwrap();
    assert_eq!(minutes[0].vix, Some(1_250));
}
