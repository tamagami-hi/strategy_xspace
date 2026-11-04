use super::*;
use time::Date;
use time::macros::date;

const DAY_ONE: Date = date!(2026 - 01 - 01);

fn row(index: usize) -> MarketRow {
    MarketRow {
        date: DAY_ONE + time::Duration::days(index as i64),
        spot_open: None,
        spot_close: None,
        vix_open: None,
        vix_close: None,
        realised_var_1s: None,
        atm_iv_open: None,
        atm_iv_close: None,
    }
}

fn with_vix(count: usize) -> Vec<MarketRow> {
    (0..count)
        .map(|index| MarketRow {
            vix_close: Some(1_000 + index as i64 * 10),
            ..row(index)
        })
        .collect()
}

fn label(labels: &BTreeMap<String, String>, regime: &str) -> Option<String> {
    labels.get(regime).cloned()
}

#[test]
fn the_vix_bucket_takes_nearest_rank_terciles_of_earlier_closes() {
    let rows = with_vix(21);
    let of = |vix| label(&regime_labels(&rows, Some(vix), None), VIX_BUCKET);
    assert_eq!(of(1_060).as_deref(), Some("low"));
    assert_eq!(of(1_061).as_deref(), Some("mid"));
    assert_eq!(of(1_130).as_deref(), Some("mid"));
    assert_eq!(of(1_131).as_deref(), Some("high"));
}

#[test]
fn fewer_than_twenty_sessions_leave_a_tercile_unknown() {
    let few = regime_labels(&with_vix(19), Some(1_000), None);
    assert_eq!(label(&few, VIX_BUCKET), None);
    let enough = regime_labels(&with_vix(20), Some(1_000), None);
    assert_eq!(label(&enough, VIX_BUCKET).as_deref(), Some("low"));
}

#[test]
fn an_unknown_vix_at_the_entry_has_no_bucket() {
    assert_eq!(
        label(&regime_labels(&with_vix(30), None, None), VIX_BUCKET),
        None
    );
}

#[test]
fn realised_vol_labels_the_previous_session_and_needs_it_known() {
    let mut rows: Vec<MarketRow> = (0..21)
        .map(|index| MarketRow {
            realised_var_1s: Some(index as f64),
            ..row(index)
        })
        .collect();
    let found = regime_labels(&rows, None, None);
    assert_eq!(label(&found, REALISED_VOL).as_deref(), Some("high"));
    rows[20].realised_var_1s = Some(0.0);
    let low = regime_labels(&rows, None, None);
    assert_eq!(label(&low, REALISED_VOL).as_deref(), Some("low"));
    rows[20].realised_var_1s = None;
    let unknown = regime_labels(&rows, None, None);
    assert_eq!(label(&unknown, REALISED_VOL), None);
}

fn closes(previous: i64) -> Vec<MarketRow> {
    let mut rows: Vec<MarketRow> = (0..25)
        .map(|index| MarketRow {
            spot_close: Some(if index < 5 { 1 } else { 100 }),
            ..row(index)
        })
        .collect();
    rows[24].spot_close = Some(previous);
    rows
}

#[test]
fn the_trend_compares_the_previous_close_with_the_twenty_session_mean() {
    let of = |previous| label(&regime_labels(&closes(previous), None, None), TREND);
    assert_eq!(of(101).as_deref(), Some("up"));
    assert_eq!(of(100).as_deref(), Some("flat"));
    assert_eq!(of(99).as_deref(), Some("down"));
}

#[test]
fn the_trend_needs_all_twenty_closes() {
    let mut rows = closes(100);
    rows[10].spot_close = None;
    assert_eq!(label(&regime_labels(&rows, None, None), TREND), None);
    assert_eq!(
        label(&regime_labels(&closes(100)[..19], None, None), TREND),
        None
    );
}

#[test]
fn the_gap_is_its_own_tercile_of_earlier_gaps() {
    let rows: Vec<MarketRow> = (0..22)
        .map(|index| MarketRow {
            spot_open: Some(1_000 + index as i64),
            spot_close: Some(1_000),
            ..row(index)
        })
        .collect();
    let of = |open| label(&regime_labels(&rows, None, Some(open)), GAP);
    assert_eq!(of(990).as_deref(), Some("down"));
    assert_eq!(of(1_010).as_deref(), Some("flat"));
    assert_eq!(of(1_050).as_deref(), Some("up"));
}

#[test]
fn only_the_filter_regimes_have_labels_to_keep() {
    assert_eq!(labels_of(VIX_BUCKET), Some(&TERCILES[..]));
    assert_eq!(labels_of(TREND), Some(&TRENDS[..]));
    assert_eq!(labels_of(GAP), None);
    assert_eq!(labels_of("moon"), None);
}
