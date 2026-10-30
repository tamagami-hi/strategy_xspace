use super::*;
use time::macros::date;

#[test]
fn the_data_model_s_example_settings_parse() {
    let settings: Settings = serde_json::from_str(
        r#"{ "slippage_pct_ppb": 5000000, "slippage_scope": "every_fill",
             "vix": { "op": "above", "value_x100": 1500, "at": "entry", "origin": null },
             "dte": [0, 1, 2], "weekdays": ["mon", "tue", "wed", "thu", "fri"],
             "excluded_dates": ["2026-08-15"], "regimes": { "vix_bucket": ["low", "mid"] } }"#,
    )
    .unwrap();
    assert_eq!(settings.slippage_pct_ppb, Some(5_000_000));
    assert_eq!(settings.slippage_scope, SlippageScope::EveryFill);
    assert_eq!(
        settings.vix,
        Some(VixFilter {
            op: VixOp::Above,
            value_x100: 1_500,
            at: VixAt::Entry,
            origin: None,
        })
    );
    assert_eq!(settings.dte, Some(vec![0, 1, 2]));
    assert_eq!(settings.weekdays.as_ref().map(Vec::len), Some(5));
    assert_eq!(settings.excluded_dates, Some(vec![date!(2026 - 08 - 15)]));
    assert_eq!(
        settings.regimes.unwrap()["vix_bucket"],
        ["low".to_string(), "mid".to_string()]
    );
}

#[test]
fn a_missing_key_is_null_and_the_scope_starts_at_every_fill() {
    let settings: Settings = serde_json::from_str(r#"{ "dte": null }"#).unwrap();
    assert_eq!(settings, Settings::default());
    assert_eq!(settings.slippage_scope, SlippageScope::EveryFill);
    assert_eq!(settings.slippage_pct_ppb, None);
}

#[test]
fn an_unknown_key_a_bad_date_or_a_bad_weekday_is_refused() {
    assert!(serde_json::from_str::<Settings>(r#"{ "slippage_pct": "0.5" }"#).is_err());
    assert!(serde_json::from_str::<Settings>(r#"{ "excluded_dates": ["2026-02-30"] }"#).is_err());
    assert!(serde_json::from_str::<Settings>(r#"{ "weekdays": ["monday"] }"#).is_err());
    assert!(
        serde_json::from_str::<Settings>(
            r#"{ "vix": { "op": "above", "value_x100": 1, "at": "close" } }"#
        )
        .is_err()
    );
}

#[test]
fn weekdays_have_their_names_and_iso_numbers() {
    assert_eq!(DayOfWeek::of(date!(2026 - 10 - 29)), DayOfWeek::Thu);
    assert_eq!(DayOfWeek::of(date!(2026 - 11 - 01)), DayOfWeek::Sun);
    for (index, day) in DayOfWeek::ALL.into_iter().enumerate() {
        assert_eq!(day.number(), index as i8 + 1);
        assert_eq!(DayOfWeek::from_number(day.number()), Some(day));
        assert_eq!(DayOfWeek::from_name(day.name()), Some(day));
    }
    assert_eq!(DayOfWeek::from_number(0), None);
    assert_eq!(DayOfWeek::from_number(8), None);
    let names: Vec<&str> = DayOfWeek::ALL.iter().map(|d| d.name()).collect();
    assert_eq!(names, ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]);
}
