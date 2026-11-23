use super::{elm, span_parts};
use crate::margin::book::{Book, netted};
use crate::margin::support::{elm_day, nifty};
use crate::results::trades::OptionType;
use crate::span::elm::ElmDay;
use crate::span::support::{BEGIN_OF_DAY, DAY, read};
use crate::span::table::Contract;
use serde::Deserialize;
use time::Date;
use time::macros::format_description;

const BOOKS: &str = include_str!("../../../fixtures/margin/books.json");
const MARGINISM: &str = include_str!("../../../fixtures/margin/marginism.json");

type Leg = (String, String, String, i64, i64);

#[derive(Deserialize)]
struct Given {
    name: String,
    legs: Vec<Leg>,
}

#[derive(Deserialize)]
struct Worked {
    name: String,
    scan: f64,
    calendar: f64,
    nov: f64,
    span: f64,
    elm: f64,
}

fn contract((_, kind, expiry, strike, _): &Leg) -> Contract {
    let expiry = Date::parse(expiry, &format_description!("[year][month][day]")).unwrap();
    let side = match OptionType::from_name(kind) {
        None => return Contract::Future { expiry },
        Some(side) => side,
    };
    Contract::Option {
        expiry,
        side,
        strike: strike * 100,
    }
}

fn books() -> Vec<(String, Book)> {
    let given: Vec<Given> = serde_json::from_str(BOOKS).unwrap();
    given
        .iter()
        .map(|book| {
            let legs = book.legs.iter().map(|leg| (contract(leg), leg.4));
            (book.legs[0].0.clone(), netted(legs))
        })
        .collect()
}

fn marginism() -> Vec<Worked> {
    serde_json::from_str(MARGINISM).unwrap()
}

fn assert_rounded_up(ours: i64, theirs: f64, what: &str) {
    let above = ours as f64 - theirs;
    assert!((0.0..1.0).contains(&above), "{what}: {ours} and {theirs}");
}

fn charged(day: &ElmDay, symbol: &str, book: &Book) -> i64 {
    let mut file = read(BEGIN_OF_DAY).unwrap();
    let commodity = file.commodities.remove(symbol).unwrap();
    elm(&commodity, book, |contract| day.rate_ppm(symbol, contract)).unwrap()
}

#[test]
fn every_book_reads_as_marginism_works_it_from_the_same_file() {
    let file = read(BEGIN_OF_DAY).unwrap();
    let day = elm_day();
    let given: Vec<Given> = serde_json::from_str(BOOKS).unwrap();
    let worked = marginism();
    assert_eq!(worked.len(), given.len());
    for (((symbol, book), worked), given) in books().iter().zip(&worked).zip(&given) {
        assert_eq!(worked.name, given.name);
        let parts = span_parts(&file.commodities[symbol], book, DAY).unwrap();
        assert_rounded_up(parts.scan, worked.scan, &worked.name);
        assert_rounded_up(parts.calendar, worked.calendar, &worked.name);
        assert_rounded_up(parts.nov, worked.nov, &worked.name);
        assert_rounded_up(parts.margin().unwrap(), worked.span, &worked.name);
        assert_rounded_up(charged(&day, symbol, book), worked.elm, &worked.name);
    }
}

#[test]
fn on_an_expiry_day_marginism_disagrees_by_design_for_it_has_no_split() {
    let place = marginism()
        .iter()
        .position(|book| book.name == "a short weekly beside a long one")
        .unwrap();
    let (_, book) = &books()[place];
    let expiry = time::macros::date!(2026 - 11 - 09);
    let ours = span_parts(&nifty(), book, expiry).unwrap().margin();
    assert_eq!(ours, Some(15_600_000));
    assert_rounded_up(1_456_780, marginism()[place].span, "with no split");
}
