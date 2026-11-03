use super::*;
use time::macros::date;

const HEADER: &str = "UNDERLYING                          ,SYMBOL    ,NOV-26     ,DEC-26     ,JAN-27     ,MAR-27     ,JUN-27     ,SEP-27     ,DEC-27     ,JUN-28     ,DEC-28     ,JUN-29     ,DEC-29     ,JUN-30     ,DEC-30     ,JUN-31     ";
const NIFTY: &str = "NIFTY 50                            ,NIFTY     ,65         ,65         ,65         ,65         ,65         ,65         ,65         ,65         ,65         ,65         ,65         ,65         ,65         ,65         ";
const BANKNIFTY: &str = "NIFTY BANK                          ,BANKNIFTY ,30         ,30         ,30         ,30         ,30         ,30         ,           ,           ,           ,           ,           ,           ,           ,           ";
const STOCKS: &str = "Derivatives on Individual Securities,Symbol    ,NOV-26     ,DEC-26     ,JAN-27     ,           ,           ,           ,           ,           ,           ,           ,           ,           ,           ,           ";
const ADANIENSOL: &str = "ADANI ENERGY SOLUTION LTD           ,ADANIENSOL,675        ,675        ,675        ,           ,           ,           ,           ,           ,           ,           ,           ,           ,           ,           ";
const BAJAJ_AUTO: &str = "BAJAJ AUTO LIMITED                  ,BAJAJ-AUTO,75         ,75         ,75         ,           ,           ,           ,           ,           ,           ,           ,           ,           ,           ,           ";
const APOLLOHOSP: &str = "APOLLO HOSPITALS ENTER. L           ,APOLLOHOSP,125        ,125        ,75         ,           ,           ,           ,           ,           ,           ,           ,           ,           ,           ,    ";

fn file(lines: &[&str], ending: &str) -> String {
    lines.iter().map(|line| format!("{line}{ending}")).collect()
}

fn excerpt() -> Vec<&'static str> {
    vec![
        HEADER, NIFTY, BANKNIFTY, STOCKS, ADANIENSOL, BAJAJ_AUTO, APOLLOHOSP,
    ]
}

fn lot(symbol: &str, month: &str, first_expiry: time::Date, lot_size: i32) -> ImportedLot {
    ImportedLot {
        symbol: symbol.to_string(),
        month: month.to_string(),
        first_expiry,
        lot_size,
    }
}

#[test]
fn the_stock_section_gives_one_lot_per_symbol_and_contract_month() {
    for ending in ["\n", "\r\n"] {
        let parsed = parse(&file(&excerpt(), ending)).unwrap();
        assert_eq!(parsed.index_rows, 2);
        assert_eq!(parsed.months, ["NOV-26", "DEC-26", "JAN-27"]);
        assert_eq!(
            parsed.lots,
            [
                lot("ADANIENSOL", "NOV-26", date!(2026 - 11 - 01), 675),
                lot("ADANIENSOL", "DEC-26", date!(2026 - 12 - 01), 675),
                lot("ADANIENSOL", "JAN-27", date!(2027 - 01 - 01), 675),
                lot("BAJAJ-AUTO", "NOV-26", date!(2026 - 11 - 01), 75),
                lot("BAJAJ-AUTO", "DEC-26", date!(2026 - 12 - 01), 75),
                lot("BAJAJ-AUTO", "JAN-27", date!(2027 - 01 - 01), 75),
                lot("APOLLOHOSP", "NOV-26", date!(2026 - 11 - 01), 125),
                lot("APOLLOHOSP", "DEC-26", date!(2026 - 12 - 01), 125),
                lot("APOLLOHOSP", "JAN-27", date!(2027 - 01 - 01), 75),
            ]
        );
    }
}

#[test]
fn a_blank_line_and_a_stock_with_no_lot_in_a_month_are_left_out() {
    let thin =
        "TINY LTD                            ,TINY      ,10         ,           ,           ";
    let mut lines = excerpt();
    lines.insert(4, "");
    lines.push(thin);
    let parsed = parse(&file(&lines, "\n")).unwrap();
    let tiny: Vec<&ImportedLot> = parsed
        .lots
        .iter()
        .filter(|lot| lot.symbol == "TINY")
        .collect();
    assert_eq!(tiny, [&lot("TINY", "NOV-26", date!(2026 - 11 - 01), 10)]);
    assert_eq!(parsed.lots.len(), 10);
}

#[test]
fn a_file_that_is_not_nse_lot_file_is_refused_naming_why() {
    let refusals = [
        (String::new(), MktlotsError::NotTheFile),
        (
            "symbol,lot\nRELIANCE,500\n".to_string(),
            MktlotsError::NotTheFile,
        ),
        (
            file(&[HEADER, NIFTY, BANKNIFTY], "\n"),
            MktlotsError::NoStockSection,
        ),
    ];
    for (text, expected) in refusals {
        assert_eq!(parse(&text), Err(expected), "{text:?}");
    }
}

#[test]
fn a_bad_lot_a_lot_under_no_month_a_bad_month_or_a_repeated_symbol_is_refused_with_its_line() {
    let half =
        "HALF LTD                            ,HALF      ,12.5       ,           ,           ";
    let orphan = "LATE LTD                            ,LATE      ,10         ,10         ,10         ,10         ";
    let nameless = "NAMELESS LTD                        ,          ,10         ";
    let spaced = "SPACED LTD                          ,TWO WORDS ,10         ";
    let refusals = [
        (
            half,
            MktlotsError::BadLot {
                line: 8,
                symbol: "HALF".into(),
                month: "NOV-26".into(),
                text: "12.5".into(),
            },
        ),
        (
            orphan,
            MktlotsError::NoMonth {
                line: 8,
                symbol: "LATE".into(),
            },
        ),
        (
            nameless,
            MktlotsError::BadSymbol {
                line: 8,
                text: String::new(),
            },
        ),
        (
            spaced,
            MktlotsError::BadSymbol {
                line: 8,
                text: "TWO WORDS".into(),
            },
        ),
        (
            APOLLOHOSP,
            MktlotsError::Repeated {
                line: 8,
                symbol: "APOLLOHOSP".into(),
            },
        ),
    ];
    for (row, expected) in refusals {
        let mut lines = excerpt();
        lines.push(row);
        assert_eq!(parse(&file(&lines, "\n")), Err(expected), "{row}");
    }
    let badly_dated = STOCKS.replacen("DEC-26", "DEC 26", 1);
    let mut lines = excerpt();
    lines[3] = &badly_dated;
    let expected = MktlotsError::BadMonth {
        line: 4,
        text: "DEC 26".into(),
    };
    assert_eq!(parse(&file(&lines, "\n")), Err(expected));
}

#[test]
fn each_refusal_says_which_line_and_what() {
    let lot = MktlotsError::BadLot {
        line: 8,
        symbol: "HALF".into(),
        month: "NOV-26".into(),
        text: "12.5".into(),
    };
    assert_eq!(
        lot.to_string(),
        "line 8: HALF's NOV-26 lot is \"12.5\", not a whole number from 1"
    );
    let none = MktlotsError::NoStockSection;
    assert_eq!(
        none.to_string(),
        "the file has no \"Derivatives on Individual Securities\" section, so no stock lot"
    );
}

#[test]
fn stock_lots_are_exact_positive_decimal_integers_that_fit_the_table() {
    for text in [
        "0",
        "-75",
        "+75",
        "75.0",
        "7.5e1",
        "1_000",
        "\"1,000\"",
        "2147483648",
        "999999999999999999999999",
        "NaN",
        "٧٥",
    ] {
        let changed = BAJAJ_AUTO.replacen("75         ", text, 1);
        let mut lines = excerpt();
        lines[5] = &changed;
        assert!(parse(&file(&lines, "\n")).is_err(), "accepted {text:?}");
    }
    let changed = BAJAJ_AUTO.replacen("75         ", "2147483647", 1);
    let parsed = parse(&file(&[HEADER, STOCKS, &changed], "\n")).unwrap();
    assert_eq!(parsed.lots[0].lot_size, i32::MAX);
}

#[test]
fn csv_quotes_commas_and_ampersands_do_not_change_a_stock_symbol_or_its_months() {
    let quoted = BAJAJ_AUTO.replacen(
        "BAJAJ AUTO LIMITED                  ",
        "\"BAJAJ, AUTO \"\"LIMITED\"\"\"",
        1,
    );
    for symbol in ["BAJAJ-AUTO", "BAJAJ&AUTO"] {
        let changed = quoted.replacen("BAJAJ-AUTO", &format!("\"{symbol}\""), 1);
        let parsed = parse(&file(&[HEADER, STOCKS, &changed], "\r\n")).unwrap();
        assert_eq!(
            parsed.lots,
            [
                lot(symbol, "NOV-26", date!(2026 - 11 - 01), 75),
                lot(symbol, "DEC-26", date!(2026 - 12 - 01), 75),
                lot(symbol, "JAN-27", date!(2027 - 01 - 01), 75),
            ]
        );
    }
}

#[test]
fn malformed_csv_and_repeated_contract_months_are_refused_with_their_line() {
    let repeated = STOCKS.replacen("DEC-26", "NOV-26", 1);
    let bad_year = STOCKS.replacen("JAN-27", "JAN-+7", 1);
    for row in [repeated, bad_year] {
        let mut lines = excerpt();
        lines[3] = &row;
        let result = parse(&file(&lines, "\n"));
        assert!(result.is_err(), "accepted {row:?}");
        assert!(result.unwrap_err().to_string().starts_with("line 4:"));
    }
    for row in [
        "\"BAJAJ AUTO LIMITED,BAJAJ-AUTO,75",
        "\"BAJAJ AUTO LIMITED\"suffix,BAJAJ-AUTO,75",
    ] {
        let result = parse(&file(&[HEADER, STOCKS, row], "\n"));
        assert!(result.is_err(), "accepted {row:?}");
        assert!(result.unwrap_err().to_string().starts_with("line 3:"));
    }
}

#[test]
fn an_index_lot_is_not_a_stock_lot_and_a_utf8_bom_is_not_part_of_the_header() {
    let index = NIFTY.replacen("65         ", "not a stock lot", 1);
    let text = format!(
        "\u{feff}{}",
        file(&[HEADER, &index, STOCKS, BAJAJ_AUTO], "\r\n")
    );
    let parsed = parse(&text).unwrap();
    assert_eq!(parsed.index_rows, 1);
    assert_eq!(parsed.lots.len(), 3);
    assert!(parsed.lots.iter().all(|row| row.symbol == "BAJAJ-AUTO"));
}
