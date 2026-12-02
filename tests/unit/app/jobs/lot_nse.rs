use super::*;
use time::macros::date;

const FIXTURE: &str = include_str!("../../../fixtures/lot_days/NSE_FO_contract_29102026.csv");
const HEADER: &str = "FinInstrmId,FinInstrmNm,TckrSymb,XpryDt,MinLot,NewBrdLotQty";
const NOV_24: &str = "1479997800";
const DEC_29: &str = "1483021800";

fn held(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn one_of_each() -> String {
    format!(
        "1,OPTIDX,NIFTY,{NOV_24},65,65\n2,FUTIDX,NIFTY,{NOV_24},65,65\n\
         3,FUTSTK,INFY,{DEC_29},400,400\n"
    )
}

fn read(rows: &str) -> Result<NseLots, NseError> {
    let text = format!("{HEADER}\n{}{rows}", one_of_each());
    read_nse(text.as_bytes(), &held(&["NIFTY", "INFY"]))
}

fn contract(kind: InstrumentKind, underlying: &str, expiry: Date) -> Contract {
    Contract {
        kind,
        underlying: underlying.to_string(),
        expiry,
    }
}

#[test]
fn a_held_underlying_s_contracts_are_kept_once_each_with_their_lot() {
    let read = read_nse(
        FIXTURE.as_bytes(),
        &held(&["NIFTY", "BANKNIFTY", "RELIANCE"]),
    )
    .unwrap();
    let (option, future, stock) = (
        InstrumentKind::IndexOption,
        InstrumentKind::IndexFuture,
        InstrumentKind::StockFuture,
    );
    let expected = [
        (contract(option, "BANKNIFTY", date!(2026 - 11 - 24)), 30),
        (contract(option, "NIFTY", date!(2026 - 11 - 03)), 65),
        (contract(option, "NIFTY", date!(2026 - 11 - 24)), 65),
        (contract(future, "BANKNIFTY", date!(2026 - 11 - 24)), 30),
        (contract(future, "NIFTY", date!(2026 - 11 - 24)), 65),
        (contract(stock, "RELIANCE", date!(2026 - 11 - 24)), 500),
        (contract(stock, "RELIANCE", date!(2026 - 12 - 29)), 500),
        (contract(stock, "RELIANCE", date!(2027 - 01 - 26)), 250),
    ];
    assert_eq!(read.contracts.into_iter().collect::<Vec<_>>(), expected);
    assert!(read.unequal.is_empty());
}

#[test]
fn the_expiry_counts_seconds_from_1980() {
    let read = read("").unwrap();
    let infy = contract(InstrumentKind::StockFuture, "INFY", date!(2026 - 12 - 29));
    assert_eq!(read.contracts.get(&infy), Some(&400));
}

#[test]
fn an_underlying_not_held_is_left_out() {
    let text = format!("{HEADER}\n{}", one_of_each());
    let read = read_nse(text.as_bytes(), &held(&["NIFTY"])).unwrap();
    assert!(
        read.contracts
            .keys()
            .all(|found| found.underlying == "NIFTY")
    );
    assert_eq!(read.contracts.len(), 2);
}

#[test]
fn a_contract_whose_two_lot_columns_differ_has_no_lot_from_the_file() {
    let read = read(&format!(
        "4,FUTSTK,INFY,{NOV_24},400,400\n5,FUTSTK,INFY,{NOV_24},400,500\n"
    ))
    .unwrap();
    let november = contract(InstrumentKind::StockFuture, "INFY", date!(2026 - 11 - 24));
    assert!(!read.contracts.contains_key(&november));
    assert_eq!(read.unequal.into_iter().collect::<Vec<_>>(), [november]);
}

#[test]
fn two_lots_for_one_contract_refuse_the_file_naming_the_line() {
    let refused = read(&format!("4,FUTIDX,NIFTY,{NOV_24},75,75\n")).unwrap_err();
    assert_eq!(
        refused,
        NseError::TwoLots {
            line: 5,
            kind: InstrumentKind::IndexFuture,
            underlying: "NIFTY".to_string(),
            expiry: date!(2026 - 11 - 24),
        }
    );
}

#[test]
fn a_lot_that_is_not_a_whole_number_from_one_is_refused() {
    for lot in ["0", "x", "12.5", ""] {
        let refused = read(&format!("4,FUTIDX,NIFTY,{DEC_29},{lot},{lot}\n")).unwrap_err();
        assert!(
            matches!(refused, NseError::BadLot { line: 5, .. }),
            "{lot}: {refused}"
        );
    }
}

#[test]
fn an_expiry_that_is_not_a_number_of_seconds_is_refused() {
    let refused = read("4,FUTIDX,NIFTY,soon,65,65\n").unwrap_err();
    assert!(
        matches!(&refused, NseError::BadExpiry { line: 5, text, .. } if text == "soon"),
        "{refused}"
    );
}

#[test]
fn a_file_without_a_lot_column_is_refused() {
    let text = "FinInstrmNm,TckrSymb,XpryDt,MinLot\nOPTIDX,NIFTY,1,65\n";
    let refused = read_nse(text.as_bytes(), &held(&["NIFTY"])).unwrap_err();
    assert_eq!(refused, NseError::NoColumn("NewBrdLotQty"));
}

#[test]
fn a_file_missing_a_kind_is_refused_before_any_row_is_kept() {
    let text = format!("{HEADER}\n1,OPTIDX,NIFTY,{NOV_24},65,65\n2,FUTIDX,NIFTY,{NOV_24},65,65\n");
    let refused = read_nse(text.as_bytes(), &held(&["NIFTY"])).unwrap_err();
    assert_eq!(refused, NseError::NoRows("FUTSTK"));
}

#[test]
fn a_day_s_file_is_named_by_its_date() {
    assert_eq!(
        contract_file(date!(2026 - 12 - 01)),
        "NSE_FO_contract_01122026.csv.gz"
    );
}
