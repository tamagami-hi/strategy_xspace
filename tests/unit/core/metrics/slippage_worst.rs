use super::*;

#[test]
fn the_worst_fills_come_first_named_by_their_trade_and_share_of_premium() {
    let analysis = analysed(&fills(), every_fill());
    let worst: Vec<_> = analysis
        .worst
        .iter()
        .map(|row| (row.fill_id, row.trade_id, row.slippage_paise, row.opens))
        .collect();
    assert_eq!(
        worst,
        [
            (2, Some(1), 1_950, false),
            (1, Some(1), 1_300, true),
            (3, Some(2), 1_300, true),
            (7, Some(4), 650, true),
            (4, Some(2), -1_300, false),
        ]
    );
    let first = &analysis.worst[0];
    assert_eq!(
        (first.decision_ltp_paise, first.fill_price_paise),
        (Some(8_000), 8_030)
    );
    assert_eq!(
        (
            first.decision_touch_paise,
            first.spread_paise,
            first.delay_paise
        ),
        (Some(8_020), Some(1_300), Some(650))
    );
    assert_eq!((first.date, first.ts, first.side), (KEPT, AT_1515, "buy"));
    assert!((first.share_of_premium.unwrap() - 1_950.0 / 521_950.0).abs() < 1e-15);
    let named = first.instrument.as_ref().unwrap();
    assert_eq!(
        (named.kind, named.underlying.as_str(), named.option_type),
        ("OPT", "NIFTY", Some("PE"))
    );
    assert_eq!(
        (named.strike_paise, named.expiry),
        (Some(2_500_000), Some(date!(2026 - 11 - 03)))
    );
}

#[test]
fn a_worst_fill_is_named_as_its_trade_traded_it_a_future_or_shares_without_an_option() {
    let mut future = trades();
    future[0].trade.option_type = None;
    future[0].trade.strike = None;
    future[1].trade.option_type = None;
    future[1].trade.strike = None;
    future[1].trade.expiry = None;
    let kept = BTreeSet::from([KEPT]);
    let analysis = slippage_analysis(&SlippageInput {
        kind: crate::exchange::UnderlyingKind::Index,
        fills: &fills(),
        trades: &future,
        kept: &kept,
        percentage: None,
        floors: &crate::results::floors::SaleFloors::default(),
        events: &[],
    });
    let kinds: Vec<_> = analysis
        .worst
        .iter()
        .map(|row| row.instrument.as_ref().map(|named| named.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            Some("FUT"),
            Some("FUT"),
            Some("EQ"),
            Some("OPT"),
            Some("EQ")
        ]
    );
    let alone = Fill {
        spread_slippage: Some(99_999),
        ..fill(40)
    };
    let analysis = analysed(&[alone], None);
    assert_eq!(analysis.worst[0].instrument, None);
}

#[test]
fn at_most_ten_worst_fills_are_listed() {
    let many: Vec<Fill> = (1..=12)
        .map(|id| Fill {
            spread_slippage: Some(i64::from(id)),
            ..fill(id)
        })
        .collect();
    let analysis = analysed(&many, None);
    assert_eq!(analysis.worst.len(), 10);
    assert_eq!(analysis.worst[0].fill_id, 12);
    assert_eq!(analysis.worst[9].fill_id, 3);
}
