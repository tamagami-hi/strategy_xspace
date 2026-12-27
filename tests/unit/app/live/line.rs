use super::*;
use crate::live::hours::Today;
use crate::live::hours::tests::monday;
use crate::live::lists::tests::{HEADER, leg_token, nfo, nse};
use crate::live::settings::LiveSetup;
use crate::live::standing::{Standing, State};
use serde_json::json;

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

fn index(last: i64, close: i64) -> Heard {
    Heard::Index {
        token: NIFTY,
        last,
        close,
    }
}

fn at(seconds: i64) -> u64 {
    (unix(monday().open) as i64 + seconds) as u64
}

#[test]
fn until_an_index_is_turned_on_only_the_indices_are_asked_for() {
    let (live, mut book) = book(&nfo(&strikes(2_300_000, 200)));
    assert_eq!(book.tokens(), [NIFTY, VIX]);
    assert!(book.hear(index(2_800_000, 0), at(-100)));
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
    book.hear(index(0, 2_800_000), at(-99));
    assert_eq!(book.asks().subscribe.len(), 202);
    book.hear(index(2_800_000 + 9 * STEP, 2_800_000), at(1));
    assert_eq!(book.asks(), Asks::default());
    book.hear(index(2_800_000 + 10 * STEP, 2_800_000), at(2));
    let asks = book.asks();
    assert_eq!((asks.subscribe.len(), asks.unsubscribe.len()), (20, 0));
}

#[test]
fn a_minute_of_an_index_that_is_on_is_handed_over_with_its_legs() {
    let (live, mut book) = book(&nfo(&[2_450_000]));
    live.turn_on(named("NIFTY")).unwrap();
    book.keep_what_is_turned_on(at(-20));
    let leg = |side, last, volume| Heard::Leg {
        token: leg_token(2_450_000, side),
        last,
        volume,
    };
    let vix = Heard::Index {
        token: VIX,
        last: 1_250,
        close: 1_240,
    };
    for second in -10..=60 {
        for heard in [
            vix,
            index(2_451_000, 1),
            leg(0, 9_000, 75),
            leg(1, 8_000, 0),
        ] {
            assert!(book.hear(heard, at(second)));
        }
        book.turn(at(second));
    }
    let (of, minutes) = live.handed(named("NIFTY")).unwrap();
    assert_eq!(of.expiry.to_string(), "2026-12-29");
    assert_eq!(minutes.len(), 1);
    let minute = &minutes[0];
    assert_eq!((minute.index, minute.vix), (Some(2_451_000), Some(1_250)));
    assert_eq!(
        (&minute.calls[..], &minute.puts[..]),
        (&[Some(9_000)][..], &[None][..])
    );
    assert!(live.handed(named("NIFTY")).is_none());
    let stranger = Heard::Leg {
        token: 77,
        last: 1,
        volume: 1,
    };
    assert!(!book.hear(stranger, at(61)));
}

#[test]
fn an_index_that_the_lists_do_not_name_and_one_too_wide_are_refused_by_name() {
    let (live, mut book) = book(&nfo(&strikes(2_300_000, 200)));
    live.turn_on(named("BANKNIFTY")).unwrap();
    book.keep_what_is_turned_on(at(1));
    book.keep_what_is_turned_on(at(2));
    let warnings = |live: &Live| live.view(monday().open)["warnings"].clone();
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
    book.hear(index(2_800_000, 0), at(3));
    book.keep_what_is_turned_on(at(4));
    assert_eq!(book.asks(), Asks::default());
    let names = warnings(&live);
    let too_many = json!({"name": "too_many_instruments", "of": "NIFTY"});
    assert!(names.as_array().unwrap().contains(&too_many), "{names}");
}

#[test]
fn the_vix_that_was_heard_before_is_known_to_an_index_turned_on_later() {
    assert!(HEADER.starts_with("instrument_token"));
    let (live, mut book) = book(&nfo(&[2_450_000]));
    let vix = Heard::Index {
        token: VIX,
        last: 1_250,
        close: 0,
    };
    book.hear(vix, at(-30));
    live.turn_on(named("NIFTY")).unwrap();
    book.keep_what_is_turned_on(at(-20));
    for second in -10..=60 {
        book.hear(index(2_451_000, 0), at(second));
        book.turn(at(second));
    }
    let (_, minutes) = live.handed(named("NIFTY")).unwrap();
    assert_eq!(minutes[0].vix, Some(1_250));
}
