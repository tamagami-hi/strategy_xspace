use super::*;
use crate::admin_rows::{AdminRows, read_admin_rows};
use crate::check_whatif::tests::{Place, what_if};
use crate::jobs::market::Span;
use ssp_core::whatif::past_file::read_past;
use time::macros::date;

fn rows(place: &Place) -> AdminRows {
    read_admin_rows(&place.path("admin.json")).unwrap()
}

fn inputs(place: &Place, again: Option<Span>) -> MarketInputs {
    let rows = rows(place);
    MarketInputs {
        data: place.path("data"),
        sessions: rows.sessions,
        rates: rows.rates,
        again,
    }
}

#[test]
fn the_nightly_scan_adds_the_days_it_lacks_and_reads_a_named_span_again() {
    let place = Place::new();
    let (holidays, going_on) = (rows(&place).holidays, AtomicBool::new(false));
    let run = |again| write(&what_if(), &inputs(&place, again), &holidays, &going_on);
    let first = run(None);
    assert_eq!((&first["days"], &first["added"]), (&json!(7), &json!(7)));
    let second = run(None);
    assert_eq!((&second["days"], &second["added"]), (&json!(7), &json!(0)));
    let span = Span {
        from: date!(2021 - 01 - 06),
        to: Some(date!(2021 - 01 - 07)),
    };
    let third = run(Some(span));
    assert_eq!((&third["days"], &third["added"]), (&json!(7), &json!(2)));
    assert_eq!(third["first_added"], json!("2021-01-06"));
    let rows = read_past(&place.path("data/whatif/minutes/NIFTY.parquet")).unwrap();
    assert_eq!(rows.len(), 7 * 376);
}

#[test]
fn a_candle_folder_that_is_gone_is_told_and_harms_no_other_part_of_the_scan() {
    let place = Place::new();
    let gone = Path::new("/no/such/candles");
    let told = write(gone, &inputs(&place, None), &[], &AtomicBool::new(false));
    assert!(told["error"].as_str().unwrap().contains("/no/such/candles"));
}
