use super::*;
use crate::replay::book::Contract;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const NEAR: Date = date!(2026 - 11 - 24);

fn archive(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/matrix-runs")
        .join(case)
}

fn nifty(case: &str, date: Date) -> Futures {
    let archive = archive(case);
    futures_of(Asked {
        archive: &archive,
        store: None,
        kind: MatrixKind::IndexFno,
        symbol: "NIFTY",
        date,
    })
}

fn tape() -> FutureTape {
    match nifty("regular", DAY) {
        Futures::Held(tape) => tape,
        Futures::Missing(why) => panic!("{why:?}"),
    }
}

fn future(expiry: Date) -> Instrument {
    Instrument {
        expiry,
        contract: Contract::Future,
    }
}

fn held(tape: &FutureTape) -> (&MatrixDay, usize) {
    let Source::Matrix { days, row } = &tape.source else {
        panic!("a matrix tape holds a candle day");
    };
    (matrix_of(days, tape.kind).unwrap(), *row)
}

#[test]
fn a_day_with_no_futures_file_is_missing_it_by_name() {
    let Futures::Missing(why) = nifty("regular", date!(2026 - 10 - 28)) else {
        panic!("a future on a day with no file");
    };
    let folder = MatrixKind::IndexFno.folder();
    let date = date!(2026 - 10 - 28);
    assert_eq!(why, NoFutures::NoFile { folder, date });
}

#[test]
fn a_second_before_the_futures_file_s_first_frame_has_no_price() {
    let tape = tape();
    let (matrix, _) = held(&tape);
    let before = matrix.second(0) - 1;
    let refused = tape.quote(&future(NEAR), before).unwrap_err();
    assert_eq!(
        refused,
        Refusal::NoPrice {
            instrument: future(NEAR),
            second: before,
            why: NoPrice::NoFrame,
        }
    );
    assert_eq!(tape.held(NEAR, before), Ok(()));
}

#[test]
fn a_quote_reads_the_frame_at_or_before_the_second_and_never_a_later_one() {
    let tape = tape();
    let (matrix, row) = held(&tape);
    let (first, next) = (matrix.second(0), matrix.second(1));
    assert!(next > first + 1);
    let quote = tape.quote(&future(NEAR), next - 1).unwrap();
    let price = matrix.price(0, row, Leg::FutCurrent, PriceField::Ltp);
    assert_eq!(Some(quote.price_paise), price);
    assert_eq!(quote.price_ms, matrix.timestamp_ms(0));
}
