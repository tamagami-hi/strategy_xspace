use super::*;
use crate::jobs::nse_freeze::FreezeKey;
use time::macros::date;

const FIXTURE: &str = include_str!("../../../fixtures/lot_days/NSE_FO_contract_29102026.csv");
const HEADER: &str = "FinInstrmId,FinInstrmNm,TckrSymb,XpryDt,MinLot,NewBrdLotQty";
const NOV_24: &str = "1479997800";
const DEC_29: &str = "1483021800";

fn one_of_each() -> String {
    format!(
        "1,OPTIDX,NIFTY,{NOV_24},65,65\n2,FUTIDX,NIFTY,{NOV_24},65,65\n\
         3,FUTSTK,INFY,{DEC_29},400,400\n4,OPTSTK,INFY,{DEC_29},400,400\n"
    )
}

fn read(rows: &str) -> Result<NseLots, NseError> {
    let text = format!("{HEADER}\n{}{rows}", one_of_each());
    read_nse(text.as_bytes())
}

fn contract(kind: InstrumentKind, underlying: &str, expiry: Date) -> Contract {
    Contract {
        kind,
        underlying: underlying.to_string(),
        expiry,
    }
}

#[test]
fn every_underlying_s_contracts_are_kept_once_each_with_their_lot() {
    let read = read_nse(FIXTURE.as_bytes()).unwrap();
    let (option, future, stock, stock_option) = (
        InstrumentKind::IndexOption,
        InstrumentKind::IndexFuture,
        InstrumentKind::StockFuture,
        InstrumentKind::StockOption,
    );
    let expected = [
        (contract(option, "BANKNIFTY", date!(2026 - 11 - 24)), 30),
        (contract(option, "NIFTY", date!(2026 - 11 - 03)), 65),
        (contract(option, "NIFTY", date!(2026 - 11 - 24)), 65),
        (contract(future, "BANKNIFTY", date!(2026 - 11 - 24)), 30),
        (contract(future, "NIFTY", date!(2026 - 11 - 24)), 65),
        (contract(future, "NIFTYFPI", date!(2026 - 11 - 24)), 1100),
        (contract(stock, "INFY", date!(2026 - 12 - 29)), 400),
        (contract(stock, "RELIANCE", date!(2026 - 11 - 24)), 500),
        (contract(stock, "RELIANCE", date!(2026 - 12 - 29)), 500),
        (contract(stock, "RELIANCE", date!(2027 - 01 - 26)), 250),
        (
            contract(stock_option, "RELIANCE", date!(2026 - 11 - 24)),
            500,
        ),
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
fn a_stock_s_options_take_one_lot_per_expiry_whatever_the_strike() {
    let read = read(&format!(
        "5,OPTSTK,INFY,{DEC_29},400,400\n6,OPTSTK,INFY,{NOV_24},400,400\n"
    ))
    .unwrap();
    let options: Vec<_> = read
        .contracts
        .into_iter()
        .filter(|(contract, _)| contract.kind == InstrumentKind::StockOption)
        .collect();
    let option = InstrumentKind::StockOption;
    let expected = [
        (contract(option, "INFY", date!(2026 - 11 - 24)), 400),
        (contract(option, "INFY", date!(2026 - 12 - 29)), 400),
    ];
    assert_eq!(options, expected);
}

#[test]
fn an_underlying_that_is_not_a_name_refuses_the_file() {
    let refused = read(&format!("4,FUTSTK,TWO WORDS,{DEC_29},400,400\n")).unwrap_err();
    assert!(
        matches!(&refused, NseError::BadUnderlying { line: 6, text } if text == "TWO WORDS"),
        "{refused}"
    );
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
            line: 6,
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
            matches!(refused, NseError::BadLot { line: 6, .. }),
            "{lot}: {refused}"
        );
    }
}

#[test]
fn an_expiry_that_is_not_a_number_of_seconds_is_refused() {
    let refused = read("4,FUTIDX,NIFTY,soon,65,65\n").unwrap_err();
    assert!(
        matches!(&refused, NseError::BadExpiry { line: 6, text, .. } if text == "soon"),
        "{refused}"
    );
}

#[test]
fn a_file_without_a_lot_column_is_refused() {
    let text = "FinInstrmNm,TckrSymb,XpryDt,MinLot\nOPTIDX,NIFTY,1,65\n";
    let refused = read_nse(text.as_bytes()).unwrap_err();
    assert_eq!(refused, NseError::NoColumn("NewBrdLotQty"));
}

#[test]
fn a_file_missing_a_kind_is_refused_before_any_row_is_kept() {
    let text = format!("{HEADER}\n1,OPTIDX,NIFTY,{NOV_24},65,65\n2,FUTIDX,NIFTY,{NOV_24},65,65\n");
    let refused = read_nse(text.as_bytes()).unwrap_err();
    assert_eq!(refused, NseError::NoRows("FUTSTK"));
    let text = format!(
        "{HEADER}\n1,OPTIDX,NIFTY,{NOV_24},65,65\n2,FUTIDX,NIFTY,{NOV_24},65,65\n\
         3,FUTSTK,INFY,{DEC_29},400,400\n"
    );
    let refused = read_nse(text.as_bytes()).unwrap_err();
    assert_eq!(refused, NseError::NoRows("OPTSTK"));
}

#[test]
fn a_day_s_file_is_named_by_its_date() {
    assert_eq!(
        contract_file(date!(2026 - 12 - 01)),
        "NSE_FO_contract_01122026.csv.gz"
    );
}

const DECEMBER_14: &str = include_str!("../../../fixtures/lot_days/NSE_FO_contract_14122026.csv");

fn key(underlying: &str, kind: InstrumentKind) -> FreezeKey {
    FreezeKey {
        underlying: underlying.to_string(),
        kind,
    }
}

#[test]
fn a_freeze_quantity_is_one_less_than_the_max_trade_qty_its_contracts_share() {
    let read = read_nse(DECEMBER_14.as_bytes()).unwrap();
    let (option, future) = (InstrumentKind::IndexOption, InstrumentKind::IndexFuture);
    let stock_option = InstrumentKind::StockOption;
    let expected = [
        (key("BANKNIFTY", option), 600),
        (key("BANKNIFTY", future), 600),
        (key("FINNIFTY", option), 1_200),
        (key("INFY", stock_option), 8_000),
        (key("MIDCPNIFTY", option), 2_800),
        (key("NIFTY", option), 1_800),
        (key("NIFTY", future), 1_800),
        (key("RELIANCE", stock_option), 10_000),
    ];
    assert_eq!(
        read.freezes.quantities.into_iter().collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn contracts_of_one_underlying_and_kind_that_disagree_or_give_none_have_no_freeze_quantity() {
    let read = read_nse(DECEMBER_14.as_bytes()).unwrap();
    let future = InstrumentKind::StockFuture;
    let unknown = [key("INFY", future), key("RELIANCE", future)];
    assert_eq!(
        read.freezes.unknown.into_iter().collect::<Vec<_>>(),
        unknown
    );
    let reliance = contract(future, "RELIANCE", date!(2027 - 01 - 26));
    assert_eq!(read.contracts.get(&reliance), Some(&250));
}

#[test]
fn a_max_trade_qty_below_two_or_not_whole_gives_no_freeze_quantity_and_keeps_the_lots() {
    let refused = [
        "0",
        "1",
        "x",
        "12.5",
        "",
        "1.8015E+03",
        "1.801000E-03",
        "E+03",
        "1.8x1E+03",
        "9.9E+99",
        "1.0E+00",
        "-1.801000E+03",
    ];
    for max in refused {
        let header = format!("{HEADER},MaxTradQty");
        let rows = format!(
            "1,OPTIDX,NIFTY,{NOV_24},65,65,{max}\n2,FUTIDX,NIFTY,{NOV_24},65,65,1801\n\
             3,FUTSTK,INFY,{DEC_29},400,400,1801\n4,OPTSTK,INFY,{DEC_29},400,400,1801\n"
        );
        let read = read_nse(format!("{header}\n{rows}").as_bytes()).unwrap();
        let nifty = key("NIFTY", InstrumentKind::IndexOption);
        assert!(!read.freezes.quantities.contains_key(&nifty), "{max}");
        assert!(read.freezes.unknown.contains(&nifty), "{max}");
        assert_eq!(read.contracts.len(), 4, "{max}");
    }
}

#[test]
fn a_max_trade_qty_in_nse_s_exponent_form_gives_its_freeze_quantity() {
    let cases = [
        ("1.801000E+03", 1_800),
        ("6.010000E+02", 600),
        ("2.250100E+04", 22_500),
        ("1.801E+3", 1_800),
        ("18010.00E-01", 1_800),
    ];
    for (max, freeze) in cases {
        let header = format!("{HEADER},MaxTradQty");
        let rows = format!(
            "1,OPTIDX,NIFTY,{NOV_24},65,65,{max}\n2,FUTIDX,NIFTY,{NOV_24},65,65,1801\n\
             3,FUTSTK,INFY,{DEC_29},400,400,1801\n4,OPTSTK,INFY,{DEC_29},400,400,1801\n"
        );
        let read = read_nse(format!("{header}\n{rows}").as_bytes()).unwrap();
        let nifty = key("NIFTY", InstrumentKind::IndexOption);
        assert_eq!(read.freezes.quantities.get(&nifty), Some(&freeze), "{max}");
    }
}

#[test]
fn a_bid_intrvl_in_nse_s_exponent_form_gives_its_tick() {
    let header = format!("{HEADER},BidIntrvl");
    let rows = format!(
        "1,OPTIDX,NIFTY,{NOV_24},65,65,5.000000E+00\n2,FUTIDX,NIFTY,{NOV_24},65,65,1.0E+01\n\
         3,FUTSTK,INFY,{DEC_29},400,400,10\n4,OPTSTK,INFY,{DEC_29},400,400,5\n"
    );
    let read = read_nse(format!("{header}\n{rows}").as_bytes()).unwrap();
    let paise = read.ticks.paise;
    assert_eq!(
        paise.get(&key("NIFTY", InstrumentKind::IndexOption)),
        Some(&5)
    );
    assert_eq!(
        paise.get(&key("NIFTY", InstrumentKind::IndexFuture)),
        Some(&10)
    );
}

#[test]
fn a_file_without_a_max_trade_qty_column_keeps_its_lots_and_knows_no_freeze_quantity() {
    let read = read("").unwrap();
    assert_eq!(read.contracts.len(), 4);
    assert!(read.freezes.quantities.is_empty());
    assert_eq!(read.freezes.unknown.len(), 4);
}

#[test]
fn a_tick_is_the_bid_intrvl_every_contract_of_the_underlying_and_kind_shares() {
    let read = read_nse(DECEMBER_14.as_bytes()).unwrap();
    let (option, future) = (InstrumentKind::IndexOption, InstrumentKind::IndexFuture);
    let expected = [
        (key("BANKNIFTY", option), 5),
        (key("BANKNIFTY", future), 20),
        (key("FINNIFTY", option), 5),
        (key("INFY", InstrumentKind::StockOption), 1),
        (key("MIDCPNIFTY", option), 5),
        (key("NIFTY", option), 5),
        (key("NIFTY", future), 10),
        (key("RELIANCE", InstrumentKind::StockOption), 5),
    ];
    assert_eq!(read.ticks.paise.into_iter().collect::<Vec<_>>(), expected);
    let future = InstrumentKind::StockFuture;
    let unknown = [key("INFY", future), key("RELIANCE", future)];
    assert_eq!(read.ticks.unknown.into_iter().collect::<Vec<_>>(), unknown);
}

#[test]
fn a_bid_intrvl_that_is_not_a_whole_number_of_paise_from_one_gives_no_tick() {
    for bid in ["0", "x", "2.5", ""] {
        let header = format!("{HEADER},BidIntrvl");
        let rows = format!(
            "1,OPTIDX,NIFTY,{NOV_24},65,65,{bid}\n2,FUTIDX,NIFTY,{NOV_24},65,65,10\n\
             3,FUTSTK,INFY,{DEC_29},400,400,10\n4,OPTSTK,INFY,{DEC_29},400,400,5\n"
        );
        let read = read_nse(format!("{header}\n{rows}").as_bytes()).unwrap();
        let nifty = key("NIFTY", InstrumentKind::IndexOption);
        assert!(read.ticks.unknown.contains(&nifty), "{bid}");
        assert_eq!(read.ticks.paise.len(), 3, "{bid}");
        assert_eq!(read.contracts.len(), 4, "{bid}");
    }
    let read = read("").unwrap();
    assert!(read.ticks.paise.is_empty());
    assert_eq!(read.ticks.unknown.len(), 4);
}
