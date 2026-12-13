use super::*;

fn bought_back_at_6_paise(on_candles: bool) -> SlippageAnalysis {
    let fills = [
        p(1, (0, Side::Sell, true, 65), AT_0920, [6, 6, 6, 6, 0]),
        p(2, (0, Side::Buy, false, 65), AT_1005, [6, 6, 6, 6, 0]),
    ];
    let kept = BTreeSet::from([KEPT]);
    slippage_analysis(&SlippageInput {
        fills: &fills,
        trades: &[viewed(1, 0, Side::Sell, (1, 2), 0)],
        kept: &kept,
        percentage: Some(Percentage {
            ppb: 500_000_000,
            scope: SlippageScope::EveryFill,
        }),
        on_candles: &OnCandles::of(on_candles),
        floors: &crate::results::floors::SaleFloors::default(),
    })
}

#[test]
fn on_candles_an_option_sale_s_percentage_stops_at_5_paise_and_a_purchase_s_does_not() {
    let analysis = bought_back_at_6_paise(true);
    assert_eq!(whole(&analysis.percentage), (Some(65 + 195), 2));
    assert_eq!(whole(&analysis.percentage_entries), (Some(65), 1));
    assert_eq!(whole(&analysis.percentage_exits), (Some(195), 1));
    let per_second = bought_back_at_6_paise(false);
    assert_eq!(whole(&per_second.percentage), (Some(195 + 195), 2));
}
