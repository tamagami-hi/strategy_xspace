use super::*;

fn bought_back_at_6_paise() -> SlippageAnalysis {
    bought_back_on(crate::exchange::UnderlyingKind::Index)
}

fn bought_back_on(kind: crate::exchange::UnderlyingKind) -> SlippageAnalysis {
    let fills = [
        p(1, (0, Side::Sell, true, 65), AT_0920, [6, 6, 6, 6, 0]),
        p(2, (0, Side::Buy, false, 65), AT_1005, [6, 6, 6, 6, 0]),
    ];
    let kept = BTreeSet::from([KEPT]);
    slippage_analysis(&SlippageInput {
        kind,
        fills: &fills,
        trades: &[viewed(1, 0, Side::Sell, (1, 2), 0)],
        kept: &kept,
        percentage: Some(Percentage {
            ppb: 500_000_000,
            scope: SlippageScope::EveryFill,
        }),
        floors: &crate::results::floors::SaleFloors::default(),
        events: &[],
    })
}

#[test]
fn an_option_sale_s_percentage_stops_at_5_paise_and_a_purchase_s_does_not() {
    let analysis = bought_back_at_6_paise();
    assert_eq!(whole(&analysis.percentage), (Some(65 + 260), 2));
    assert_eq!(whole(&analysis.percentage_entries), (Some(65), 1));
    assert_eq!(whole(&analysis.percentage_exits), (Some((10 - 6) * 65), 1));
}

#[test]
fn a_stock_run_s_option_sale_stops_at_a_stock_option_s_tick_with_no_floor_kept() {
    let analysis = bought_back_on(crate::exchange::UnderlyingKind::Stock);
    assert_eq!(whole(&analysis.percentage_entries), (Some(195), 1));
    assert_eq!(whole(&analysis.percentage_exits), (Some(195), 1));
}
