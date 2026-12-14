use super::*;

fn with_trades(trades: &[ViewTrade]) -> SlippageAnalysis {
    let kept = BTreeSet::from([KEPT]);
    slippage_analysis(&SlippageInput {
        kind: crate::exchange::UnderlyingKind::Index,
        fills: &fills(),
        trades,
        kept: &kept,
        percentage: every_fill(),
        floors: &crate::results::floors::SaleFloors::default(),
        events: &[],
    })
}

#[test]
fn a_trade_whose_slippage_is_unknown_is_counted_and_said_beside_the_per_trade_average() {
    let known = with_trades(&trades());
    assert_eq!((known.unknown_trades, known.labels.len()), (0, 0));
    let mut one = trades();
    one[0].trade.spread_slippage = None;
    let analysis = with_trades(&one);
    assert_eq!(real(&analysis.per_trade), (325.0, 2));
    assert_eq!(analysis.unknown_trades, 1);
    assert_eq!(
        analysis.labels,
        ["1 trade with no seen price, left out of the per-trade average"]
    );
    let mut two = one;
    two[2].trade.spread_slippage = None;
    let analysis = with_trades(&two);
    assert_eq!(real(&analysis.per_trade), (0.0, 1));
    assert_eq!(
        (analysis.unknown_trades, analysis.labels),
        (
            2,
            vec!["2 trades with no seen price, left out of the per-trade average".to_string()]
        )
    );
}

#[test]
fn a_fill_with_no_decision_price_leaves_the_totals_unknown_and_the_rest_counted() {
    let mut unknown = fills();
    unknown[1].decision = DecisionPrices {
        ltp: None,
        bid: None,
        ask: None,
    };
    unknown[1].spread_slippage = None;
    let analysis = analysed(&unknown, every_fill());
    assert_eq!(whole(&analysis.total), (None, 5));
    assert_eq!(whole(&analysis.exits), (None, 2));
    assert_eq!(whole(&analysis.entries), (Some(3_250), 3));
    assert_eq!(whole(&analysis.split.total.spread), (None, 5));
    assert_eq!(whole(&analysis.split.total.delay), (None, 5));
    assert_eq!(whole(&analysis.split.entries.delay), (Some(1_300), 3));
    assert_eq!(real(&analysis.per_fill), (487.5, 4));
    assert_eq!(real(&analysis.split.per_fill.spread), (162.5, 4));
    assert_eq!(real(&analysis.split.per_fill.delay), (325.0, 4));
    assert_eq!(analysis.unknown_fills, 1);
    assert_eq!(analysis.distribution.n, 4);
    assert_eq!(analysis.worst.len(), 4);
    let first = &analysis.by_leg[0].figures;
    assert_eq!(
        (first.slippage_paise, first.spread_paise, first.delay_paise),
        (None, None, None)
    );
    assert_eq!(
        analysis.labels,
        [
            "1 fill with no seen price",
            "1 fill with no touch at its decision second, so its spread and delay are unknown"
        ]
    );
}
