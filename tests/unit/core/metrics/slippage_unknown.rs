use super::*;

fn with_trades(trades: &[ViewTrade]) -> SlippageAnalysis {
    let kept = BTreeSet::from([KEPT]);
    slippage_analysis(&SlippageInput {
        fills: &fills(),
        trades,
        kept: &kept,
        percentage: every_fill(),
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
