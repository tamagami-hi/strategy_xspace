use super::*;
use crate::adjust::support::{SECOND_0, daily, run, simulated};
use crate::costs::units::NANO;
use crate::results::settings::SlippageScope;
use time::macros::date;

const NEARLY_ALL: i64 = 999_999_000;

fn viewed() -> Adjusted {
    let day = simulated(date!(2026 - 10 - 29), SECOND_0, 12_710);
    let days = [daily(date!(2026 - 10 - 29), &day, Some(5), None, None)];
    let stored = Stored {
        fills: &day.fills,
        trades: &day.trades,
        days: &days,
        path: &[],
    };
    let settings = Settings {
        slippage_pct_ppb: Some(NEARLY_ALL),
        slippage_scope: SlippageScope::EntryOnly,
        ..Settings::default()
    };
    adjust(&stored, &settings, &run(true))
}

#[test]
fn a_view_of_any_run_never_takes_an_option_sale_below_its_floor() {
    let viewed = viewed();
    let sale = viewed.trades[0].trade.entry_price;
    assert_eq!(sale, 10_140);
    assert_eq!(
        viewed.trades[0].pct_slippage,
        Some((sale - 5) as i128 * 65 * NANO)
    );
}

#[test]
fn a_view_names_the_tick_each_kept_fill_s_percentage_landed_on() {
    let viewed = viewed();
    let trade = &viewed.trades[0].trade;
    let exit = trade.exit_fill_id.unwrap();
    let expected = BTreeMap::from([(trade.entry_fill_id, 5), (exit, 5)]);
    assert_eq!(viewed.fill_ticks, expected);
}
