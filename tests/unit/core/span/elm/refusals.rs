use crate::span::elm::ElmDay;
use crate::span::refusal::Refusal;
use crate::span::support::{CONTRACT_ELM, DAY, STOCK_ELM, elm_of};
use time::macros::date;

fn read(contracts: &str, stocks: &str) -> Result<ElmDay, Refusal> {
    elm_of(Some(contracts), Some(stocks), &["NIFTY", "M&M"])
}

fn contract_refusal(from: &str, to: &str) -> Refusal {
    assert!(CONTRACT_ELM.contains(from), "no {from}");
    read(&CONTRACT_ELM.replacen(from, to, 1), STOCK_ELM).unwrap_err()
}

fn stock_refusal(from: &str, to: &str) -> Refusal {
    assert!(STOCK_ELM.contains(from), "no {from}");
    read(CONTRACT_ELM, &STOCK_ELM.replacen(from, to, 1)).unwrap_err()
}

fn bad(what: &'static str, of: &str, found: &str, wanted: &'static str) -> Refusal {
    Refusal::Value {
        what,
        of: of.to_string(),
        found: found.to_string(),
        wanted,
    }
}

#[test]
fn a_stock_file_of_another_trade_date_is_refused() {
    let found = date!(2026 - 11 - 05);
    assert_eq!(
        stock_refusal("Trade Date 04-Nov-2026", "Trade Date 05-Nov-2026"),
        Refusal::Date { found, named: DAY }
    );
}

#[test]
fn a_stock_file_that_names_no_trade_date_is_refused() {
    let missing = Refusal::Missing("trade date in the stock ELM's heading");
    assert_eq!(stock_refusal("for Trade Date 04-Nov-2026", ""), missing);
    assert_eq!(
        stock_refusal("Trade Date 04-Nov-2026", "Trade Date 31-Nov-2026"),
        missing
    );
    let five = "Sr No.,Symbol,Instrument Type,Normal ELM Margin%,Additional ELM% for Trade Date 04-Nov-2026\n";
    assert_eq!(read(CONTRACT_ELM, five).unwrap_err(), missing);
}

#[test]
fn a_total_that_is_not_its_parts_is_refused() {
    let refused = stock_refusal("3.5,1.75,5.25", "3.5,1.75,5.5");
    let wanted = "its normal plus its additional";
    assert_eq!(refused, bad("the total ELM", "M&M", "5.5", wanted));
}

#[test]
fn two_files_that_give_one_future_two_rates_are_refused() {
    let refused = stock_refusal("3.5,1.75,5.25", "3.5,2,5.5");
    assert_eq!(refused, Refusal::ElmDisagrees("M&M".to_string()));
}

#[test]
fn a_rate_that_is_not_a_percentage_is_refused_and_never_read_as_0() {
    let wanted = "a percentage of 0 or more";
    for found in ["", "n/a", "-2", "2%"] {
        let to = format!("23-NOV-2026,24000,CE,0,{found}");
        assert_eq!(
            contract_refusal("23-NOV-2026,24000,CE,0,2", &to),
            bad("an ELM rate", "NIFTY", found, wanted)
        );
    }
    assert_eq!(
        stock_refusal("OTH,3.5,1.75,5.25", "OTH,3.5,,5.25"),
        bad("an ELM rate", "M&M", "", wanted)
    );
}

#[test]
fn a_sixth_column_that_is_not_0_is_refused() {
    let refused = contract_refusal("24000,CE,0,2", "24000,CE,1.5,2");
    let Refusal::NotModelled { of, found, .. } = &refused else {
        panic!("{refused}");
    };
    assert_eq!((of.as_str(), found.as_str()), ("NIFTY", "1.5"));
}

#[test]
fn a_contract_the_row_does_not_spell_is_refused() {
    let nifty = |what, found, wanted| bad(what, "NIFTY", found, wanted);
    for (from, to, refused) in [
        (
            "23-NOV-2026,24000,CE",
            "31-NOV-2026,24000,CE",
            nifty("an expiry", "31-NOV-2026", "a date written DD-MMM-YYYY"),
        ),
        (
            "24000,CE",
            "24000,XX",
            nifty("the option type", "XX", "CE, PE or XX"),
        ),
        (
            "24000,CE",
            "24000,CA",
            nifty("the option type", "CA", "CE, PE or XX"),
        ),
        (
            "24000,CE",
            "24000.005,CE",
            nifty("a strike", "24000.005", "an amount of whole paise"),
        ),
    ] {
        assert_eq!(contract_refusal(from, to), refused, "{to}");
    }
}

#[test]
fn a_contract_or_a_stock_given_twice_is_refused() {
    let refused = contract_refusal("24000,PE,0,2", "24000,CE,0,2");
    assert!(
        matches!(&refused, Refusal::Twice(what) if what.contains("NIFTY") && what.contains("2400000")),
        "{refused}"
    );
    assert_eq!(
        stock_refusal("2,M&M,OTM,5.25,1.75,7", "2,M&M,OTH,3.5,1.75,5.25"),
        Refusal::Twice("M&M's ELM".to_string())
    );
}

#[test]
fn an_instrument_type_that_is_neither_is_refused() {
    let refused = stock_refusal("SBIN,OTH", "SBIN,ITM");
    let wanted = "OTH or OTM";
    assert_eq!(
        refused,
        bad("the ELM's instrument type", "SBIN", "ITM", wanted)
    );
}

#[test]
fn a_row_of_another_width_is_refused() {
    let refused = contract_refusal("24000,CE,0,2", "24000,CE,2");
    assert!(matches!(refused, Refusal::Read(_)), "{refused}");
    let all = CONTRACT_ELM.replace(",0,", ",");
    let refused = read(&all, STOCK_ELM).unwrap_err();
    assert!(matches!(refused, Refusal::Read(_)), "{refused}");
}
