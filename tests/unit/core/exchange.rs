use super::*;

#[test]
fn every_index_row_names_its_exchange_and_its_derivatives_segment() {
    let names = [
        "BANKEX",
        "BANKNIFTY",
        "FINNIFTY",
        "INDIAVIX",
        "MIDCPNIFTY",
        "NIFTY",
        "SENSEX",
    ];
    let rows: Vec<(&str, Option<(&str, &str)>)> = names
        .into_iter()
        .map(|name| {
            let exchange = exchange_of(UnderlyingKind::Index, name);
            (name, exchange.map(|e| (e.name(), e.derivatives_segment())))
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("BANKEX", Some(("BSE", "BFO"))),
            ("BANKNIFTY", Some(("NSE", "NFO"))),
            ("FINNIFTY", Some(("NSE", "NFO"))),
            ("INDIAVIX", Some(("NSE", "NFO"))),
            ("MIDCPNIFTY", Some(("NSE", "NFO"))),
            ("NIFTY", Some(("NSE", "NFO"))),
            ("SENSEX", Some(("BSE", "BFO"))),
        ]
    );
}

#[test]
fn an_index_with_no_row_has_no_exchange() {
    for name in ["NIFTYNXT50", "SENSEX50", "nifty", "NIFTY ", ""] {
        assert_eq!(exchange_of(UnderlyingKind::Index, name), None, "{name:?}");
    }
}

#[test]
fn every_stock_is_nse_s() {
    for symbol in ["RELIANCE", "M&M", "BAJAJ-AUTO", "SENSEX"] {
        assert_eq!(
            exchange_of(UnderlyingKind::Stock, symbol),
            Some(Exchange::Nse),
            "{symbol}"
        );
    }
}

#[test]
fn the_two_exchanges_are_named_as_the_tables_and_the_keys_spell_them() {
    let found: Vec<(&str, &str)> = Exchange::ALL
        .into_iter()
        .map(|exchange| (exchange.name(), exchange.derivatives_segment()))
        .collect();
    assert_eq!(found, [("NSE", "NFO"), ("BSE", "BFO")]);
    for exchange in Exchange::ALL {
        assert_eq!(Exchange::from_name(exchange.name()), Some(exchange));
    }
    assert_eq!(Exchange::from_name("NFO"), None);
    assert_eq!(Exchange::from_name("nse"), None);
}
