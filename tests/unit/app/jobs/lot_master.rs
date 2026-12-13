use super::*;
use time::macros::date;

const HEADER: &str =
    "EXCH_ID,SEGMENT,INSTRUMENT,UNDERLYING_SYMBOL,SERIES,LOT_SIZE,SM_EXPIRY_DATE,DISPLAY_NAME";
const ONE_OF_EACH: &str = "NSE,D,OPTIDX,NIFTY,NA,65.0,2026-11-24,x\n\
    NSE,D,FUTIDX,NIFTY,NA,65.0,2026-11-24,x\n\
    NSE,D,FUTSTK,TCS,NA,175.0,2026-11-24,x\n\
    NSE,D,OPTSTK,TCS,NA,175.0,2026-11-24,x\n\
    NSE,E,EQUITY,TCS,EQ,1.0,0001-01-01,x\n";

fn read(rows: &str) -> Result<Master, MasterError> {
    read_master(format!("{HEADER}\n{ONE_OF_EACH}{rows}").as_bytes())
}

fn fixture() -> Master {
    let text = include_str!("../../../fixtures/lot_master/api-scrip-master-detailed.csv");
    read_master(text.as_bytes()).unwrap()
}

fn contract(kind: InstrumentKind, underlying: &str, expiry: Date) -> Contract {
    Contract {
        kind,
        underlying: underlying.to_string(),
        expiry,
    }
}

#[test]
fn each_contract_is_held_once_with_its_whole_lot() {
    let master = fixture();
    let expected = [
        (
            InstrumentKind::IndexOption,
            "NIFTY",
            date!(2026 - 11 - 24),
            65,
        ),
        (
            InstrumentKind::IndexOption,
            "SENSEX",
            date!(2027 - 02 - 25),
            20,
        ),
        (
            InstrumentKind::IndexFuture,
            "NIFTY",
            date!(2026 - 11 - 24),
            65,
        ),
        (
            InstrumentKind::StockFuture,
            "RELIANCE",
            date!(2026 - 11 - 24),
            500,
        ),
        (
            InstrumentKind::StockFuture,
            "RELIANCE",
            date!(2026 - 12 - 29),
            500,
        ),
        (
            InstrumentKind::StockFuture,
            "RELIANCE",
            date!(2027 - 01 - 26),
            250,
        ),
        (
            InstrumentKind::StockOption,
            "RELIANCE",
            date!(2026 - 11 - 24),
            500,
        ),
    ]
    .map(|(kind, underlying, expiry, lot)| (contract(kind, underlying, expiry), lot));
    assert_eq!(master.contracts, BTreeMap::from(expected));
}

#[test]
fn an_equity_comes_from_its_own_exchange_and_series_eq_only() {
    let master = fixture();
    let held: Vec<(&str, i32)> = master
        .equities
        .iter()
        .map(|(stock, lot)| (stock.as_str(), *lot))
        .collect();
    assert_eq!(held, [("RELIANCE", 1), ("TCS", 1)]);
}

#[test]
fn a_stock_s_bse_cash_row_never_meets_its_nse_row() {
    let master = read("BSE,E,EQUITY,TCS,A,5.0,0001-01-01,x\n");
    assert_eq!(master.map(|master| master.equities["TCS"]), Ok(1));
}

#[test]
fn an_index_on_the_other_exchange_is_not_its_contract() {
    let master = read("BSE,D,OPTIDX,NIFTY,NA,999.0,2026-11-24,x\n").unwrap();
    let nifty = contract(InstrumentKind::IndexOption, "NIFTY", date!(2026 - 11 - 24));
    assert_eq!(master.contracts[&nifty], 65);
}

#[test]
fn a_lot_that_is_not_a_whole_number_from_one_refuses_the_file_naming_its_line() {
    for bad in ["65.5", "0.0", "-65.0", "", "sixty", "99999999999.0"] {
        let row = format!("NSE,D,FUTSTK,INFY,NA,{bad},2026-11-24,x\n");
        let refused = read(&row).unwrap_err().to_string();
        assert!(
            refused.contains("line 7") && refused.contains("INFY"),
            "{refused}"
        );
    }
}

#[test]
fn a_contract_with_an_unreadable_expiry_refuses_the_file() {
    for bad in ["24-11-2026", "", "2026-13-01", "2026-11-24 14:30:00"] {
        let row = format!("NSE,D,FUTSTK,INFY,NA,300.0,{bad},x\n");
        let refused = read(&row).unwrap_err().to_string();
        assert!(
            refused.contains("line 7") && refused.contains("expiry"),
            "{refused}"
        );
    }
}

#[test]
fn two_lots_for_one_contract_refuse_the_file() {
    let refused = read("NSE,D,OPTIDX,NIFTY,NA,75.0,2026-11-24,x\n").unwrap_err();
    assert!(refused.to_string().contains("two lots"), "{refused}");
}

#[test]
fn one_stock_listed_twice_refuses_the_file() {
    let refused = read("NSE,E,EQUITY,TCS,EQ,1.0,0001-01-01,x\n").unwrap_err();
    assert!(refused.to_string().contains("twice"), "{refused}");
}

#[test]
fn a_blank_or_spaced_underlying_refuses_the_file() {
    for bad in ["", "TWO WORDS"] {
        let row = format!("NSE,D,FUTSTK,{bad},NA,300.0,2026-11-24,x\n");
        let refused = read(&row).unwrap_err().to_string();
        assert!(refused.contains("line 7"), "{refused}");
    }
}

#[test]
fn a_missing_column_refuses_the_file_naming_it() {
    let refused = read_master("EXCH_ID,SEGMENT,INSTRUMENT\nNSE,D,OPTIDX\n".as_bytes());
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("UNDERLYING_SYMBOL"), "{refused}");
}

#[test]
fn a_cut_off_row_refuses_the_file() {
    assert!(read("NSE,D,FUTSTK,INFY").is_err());
}

#[test]
fn a_file_missing_a_whole_instrument_is_refused_naming_it() {
    let rows = ONE_OF_EACH.replace("NSE,E,EQUITY,TCS,EQ,1.0,0001-01-01,x\n", "");
    let refused = read_master(format!("{HEADER}\n{rows}").as_bytes()).unwrap_err();
    assert!(refused.to_string().contains("equity"), "{refused}");
}

#[test]
fn a_stray_byte_in_a_column_nobody_reads_changes_nothing() {
    let text = format!("{HEADER}\n{ONE_OF_EACH}");
    let mut bytes = text.into_bytes();
    bytes.pop();
    bytes.pop();
    bytes.extend([0xff, b'\n']);
    assert!(read_master(bytes.as_slice()).is_ok());
}

#[test]
fn a_stock_option_is_held_by_its_stock_and_expiry_once_whatever_its_strike() {
    let rows = "NSE,D,OPTSTK,TCS,NA,175.0,2026-11-24,x\n\
        BSE,D,OPTSTK,TCS,NA,175.0,2026-11-24,x\n";
    let master = read(rows).unwrap();
    let tcs = contract(InstrumentKind::StockOption, "TCS", date!(2026 - 11 - 24));
    assert_eq!(master.contracts[&tcs], 175);
    let refused = read("NSE,D,OPTSTK,TCS,NA,350.0,2026-11-24,x\n").unwrap_err();
    assert!(refused.to_string().contains("stock_option"), "{refused}");
}

#[test]
fn a_file_with_no_stock_option_is_refused_naming_the_kind() {
    let rows = ONE_OF_EACH.replace("NSE,D,OPTSTK,TCS,NA,175.0,2026-11-24,x\n", "");
    let refused = read_master(format!("{HEADER}\n{rows}").as_bytes()).unwrap_err();
    assert_eq!(refused, MasterError::NoRows("stock_option"));
}
