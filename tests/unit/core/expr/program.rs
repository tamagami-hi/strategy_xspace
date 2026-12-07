use crate::expr::support::{compiled, env, refused};
use crate::expr::{
    BarFeed, DataMode, E_EXPR_PARSE, E_EXPR_TYPE, E_SERIES_FOR_MODE, ExtraColumn, FeedKind,
    FutureSlot, SeriesUse, Source, Timeframe, ValueType, compile,
};

fn type_error_at(text: &str, offset: usize) {
    let errors = refused(text);
    assert_eq!(errors.len(), 1, "{text}: {errors:?}");
    assert_eq!(errors[0].code, E_EXPR_TYPE, "{text}");
    assert_eq!(errors[0].offset, offset, "{text}: {errors:?}");
}

#[test]
fn a_parse_failure_is_the_one_error_returned() {
    let errors = refused("spot >");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, E_EXPR_PARSE);
    assert_eq!(errors[0].offset, 6);
}

#[test]
fn a_literal_meeting_a_price_holds_at_most_two_decimals() {
    assert!(refused("spot > 24987.35").is_empty());
    type_error_at("spot > 24987.355", 7);
    type_error_at("spot + 1.125", 7);
    type_error_at("24987.355 < spot", 0);
    type_error_at("spot crosses_above 1.125", 19);
}

#[test]
fn a_literal_too_large_for_paise_is_refused() {
    type_error_at("spot > 999999999999999999999", 7);
}

#[test]
fn a_literal_too_large_for_a_number_is_refused() {
    let digits = "9".repeat(400);
    type_error_at(&digits, 0);
}

#[test]
fn a_price_multiplied_needs_no_rupee_reading() {
    assert!(refused("spot * 1.125 > 5").is_empty());
}

#[test]
fn a_number_parameter_meets_a_price_as_a_literal_does() {
    assert!(refused(r#"spot > param("level")"#).is_empty());
    type_error_at(r#"spot > param("fine")"#, 7);
}

#[test]
fn literals_worked_together_meet_a_price_as_one_literal_does() {
    assert!(refused("spot > 24900 + 50").is_empty());
    assert!(refused(r#"spot > param("level") - 25"#).is_empty());
    assert!(refused("spot < 2 * 12450 and spot > 49800 / 2.5").is_empty());
    assert!(refused("spot - (0.1 + 0.2) > 0").is_empty());
    type_error_at("spot > 0.005 + 0.001", 7);
    type_error_at("spot > 100 / 3", 7);
    type_error_at("spot > 1 / 0", 7);
    type_error_at(r#"spot > param("fine") * 3"#, 7);
    assert!(refused("spot crosses_above 24900 + 50").is_empty());
    let digits = "9".repeat(40);
    type_error_at(&format!("spot > {digits} + 1"), 7);
}

#[test]
fn literals_worked_together_away_from_a_price_stay_numbers() {
    assert!(refused("spot * 2 > 100 / 3").is_empty());
    assert!(refused(r#"spot > param("pct") + 1"#).is_empty());
}

#[test]
fn names_nothing_declared_are_refused() {
    type_error_at("nothing > 1", 0);
    type_error_at("spot > nothing(1)", 7);
    type_error_at(r#"param("nothing") > 1"#, 0);
    type_error_at(r#"leg("l9").pnl > 1"#, 0);
}

#[test]
fn the_kinds_of_values_do_not_mix() {
    type_error_at(r#"spot + "x""#, 0);
    type_error_at("time > 5", 0);
    type_error_at("time > 5m", 0);
    type_error_at("5m > 09:20:00", 0);
    type_error_at("time + 5m", 0);
    type_error_at("true + 1", 0);
    type_error_at("spot and true", 0);
    type_error_at("true or spot", 8);
    type_error_at("not spot", 4);
    type_error_at(r#"- "x""#, 0);
    type_error_at(r#"weekday < "mon""#, 0);
    type_error_at("true < false", 0);
}

#[test]
fn equality_reads_strings_bools_and_times() {
    assert!(refused(r#"weekday == param("day")"#).is_empty());
    assert!(refused("(spot > 1) == true").is_empty());
    assert!(refused(r#"time >= param("start") and param("wait") <= 5m"#).is_empty());
}

#[test]
fn every_error_is_returned_at_once() {
    let errors = refused(r#"nothing > 1 and spot + "x" > 2.125 or not 5"#);
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert_eq!(errors[0].offset, 0);
    assert_eq!(errors[1].offset, 16);
    assert_eq!(errors[2].offset, 42);
}

#[test]
fn a_crossing_needs_a_series_on_at_least_one_side() {
    type_error_at("5 crosses_above 4", 0);
    type_error_at("dte crosses_above 4", 0);
    type_error_at(r#"weekday crosses_above spot"#, 0);
}

#[test]
fn indexing_needs_a_series_of_price_or_number() {
    type_error_at("5[1]", 0);
    type_error_at("time[1]", 0);
    type_error_at("(spot > 1)[1]", 0);
    assert!(refused("(spot + 1)[1] > 2").is_empty());
}

#[test]
fn series_with_fields_refuse_unknown_fields_and_bare_use() {
    type_error_at(r#"future("current").mid"#, 0);
    type_error_at(r#"future("current").iv"#, 0);
    type_error_at(r#"option("atm","CE").nothing"#, 0);
    type_error_at(r#"bar(spot,"5m").ltp"#, 0);
    type_error_at(r#"leg("l1").ltp"#, 0);
    type_error_at(r#"bar(spot,"5m") > 1"#, 0);
    type_error_at(r#"leg("l1") > 1"#, 0);
    type_error_at("spot.ltp", 0);
}

#[test]
fn a_bare_future_or_option_is_its_last_price() {
    assert_eq!(
        compiled(r#"option("atm","CE")"#).result_type(),
        ValueType::Price
    );
    assert!(refused(r#"future("mid") > 100.05"#).is_empty());
}

#[test]
fn the_references_are_checked_against_their_lists() {
    type_error_at(r#"future("near")"#, 7);
    type_error_at(r#"future(1)"#, 7);
    type_error_at(r#"future()"#, 0);
    type_error_at(r#"option("atm+x","CE")"#, 7);
    type_error_at(r#"option("otm","CE")"#, 7);
    type_error_at(r#"option("atmx3","CE")"#, 7);
    type_error_at(r#"option("atm+-3","CE")"#, 7);
    type_error_at(r#"option("strike:0","CE")"#, 7);
    type_error_at(r#"future(weekday)"#, 7);
    type_error_at(r#"option("strike:1.125","CE")"#, 7);
    type_error_at(r#"option("atm","XE")"#, 13);
    type_error_at(r#"option("atm")"#, 0);
    type_error_at(r#"vix(1)"#, 4);
    type_error_at(r#"leg(1).pnl"#, 4);
    type_error_at(r#"param(1)"#, 6);
}

#[test]
fn a_bar_series_needs_a_named_source_and_a_listed_timeframe() {
    type_error_at(r#"bar(spot + 1,"5m").close"#, 4);
    type_error_at(r#"bar(vix,"5m").close"#, 4);
    type_error_at(r#"bar(mtm,"5m").close"#, 4);
    type_error_at(r#"bar(spot,"7m").close"#, 9);
    type_error_at(r#"candles(spot,5).close"#, 13);
    type_error_at(r#"bar(spot).close"#, 0);
}

#[test]
fn the_result_type_is_the_expressions() {
    assert_eq!(compiled("spot > 1").result_type(), ValueType::Bool);
    assert_eq!(compiled("spot - 1").result_type(), ValueType::Price);
    assert_eq!(compiled("-mtm").result_type(), ValueType::Price);
    assert_eq!(compiled("spot * 2").result_type(), ValueType::Number);
    assert_eq!(compiled("spot + spot * 2").result_type(), ValueType::Number);
    assert_eq!(compiled("vix + 1").result_type(), ValueType::Number);
    assert_eq!(compiled("time").result_type(), ValueType::Time);
    assert_eq!(compiled("5m").result_type(), ValueType::Duration);
    assert_eq!(compiled("weekday").result_type(), ValueType::Text);
    assert_eq!(
        compiled(r#"param("pct") * dte"#).result_type(),
        ValueType::Number
    );
}

#[test]
fn seconds_are_used_only_by_what_reads_them() {
    assert_eq!(compiled("spot > 1").series_uses(), [SeriesUse::Seconds]);
    assert_eq!(compiled("dte > 1").series_uses(), []);
    assert_eq!(
        compiled(r#"bar(spot,"5m").close > 1"#).series_uses(),
        [SeriesUse::DerivedBars(Timeframe::Minutes(5))]
    );
    assert_eq!(
        compiled(r#"candles(spot,"1d").close > spot"#).series_uses(),
        [SeriesUse::Seconds, SeriesUse::BrokerCandles(Timeframe::Day)]
    );
}

#[test]
fn the_extra_columns_are_oi_and_volume_as_read() {
    assert_eq!(compiled("spot > 1").extra_columns(), []);
    assert_eq!(
        compiled(r#"future("far").oi > 1"#).extra_columns(),
        [ExtraColumn::Oi]
    );
    assert_eq!(
        compiled(r#"option("atm","PE").volume > bar(spot,"5m").volume"#).extra_columns(),
        [ExtraColumn::Volume]
    );
}

#[test]
fn a_feed_is_shared_and_counts_the_samples_its_lookback_needs() {
    let program = compiled(
        r#"bar(future("current"),"5m").close[3] > bar(future("current"),"5m").open
           and bar(future("current"),"5m")[1].high[2] > candles(spot,"1m").close"#,
    );
    assert_eq!(
        program.bar_feeds(),
        [
            BarFeed {
                source: Source::Future(FutureSlot::Current),
                timeframe: Timeframe::Minutes(5),
                kind: FeedKind::Derived,
                samples: 4,
            },
            BarFeed {
                source: Source::Spot,
                timeframe: Timeframe::Minutes(1),
                kind: FeedKind::Candle,
                samples: 1,
            },
        ]
    );
}

#[test]
fn an_ohlc_run_refuses_what_a_candle_does_not_carry() {
    let ohlc = |text: &str| {
        let mut run = env();
        run.data_mode = Some(DataMode::Ohlc);
        compile(text, &run).err().unwrap_or_default()
    };
    assert!(ohlc(r#"option("atm","CE").ltp > 1"#).is_empty());
    for field in ["bid", "ask", "mid", "iv", "delta"] {
        let errors = ohlc(&format!(r#"option("atm","CE").{field} > 1"#));
        assert_eq!(errors.len(), 1, "{field}");
        assert_eq!(errors[0].code, E_SERIES_FOR_MODE);
    }
    let mut saved = env();
    saved.data_mode = None;
    assert!(compile(r#"option("atm","CE").bid > 1"#, &saved).is_ok());
}

#[test]
fn a_contract_read_by_name_is_kept_apart_from_one_read_through_a_series() {
    let future = Source::Future(FutureSlot::Current);
    let named = compiled(r#"future("current").ltp > 0"#);
    assert_eq!(named.named_sources(), [future]);
    assert_eq!(named.sources(), []);
    let series = compiled(r#"sma(bar(future("current"), "1m").close, 2) > 0"#);
    assert_eq!(series.sources(), [future]);
    assert_eq!(series.named_sources(), []);
    let option = compiled(r#"option("atm", "CE").oi > 0"#);
    assert!(matches!(option.named_sources(), [Source::Option(_)]));
}
