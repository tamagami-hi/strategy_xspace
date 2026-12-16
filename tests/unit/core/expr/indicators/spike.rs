use super::{Spike, SpikePart, SpikeRule};
use crate::archive::layout::parse_date;
use crate::archive::support::fixtures;
use crate::expr::indicators::profile::profile;
use crate::expr::support::{OPEN, Tape, env};
use crate::expr::{
    E_EXPR_TYPE, E_INDICATOR_INPUT, Env, MinuteSeries, OptionRef, Side, Source, StraddleRef,
    Strike, Underlying, Value, compile,
};
use crate::market_table::minutes::{MinuteRow, earlier_days};
use serde_json::Value as Json;
use time::Date;

const ATM: StraddleRef = StraddleRef::At(Strike::Atm(0));
const SERIES: MinuteSeries = MinuteSeries::AtmStraddle;
const TOLERANCE: f64 = 1e-9;

struct Fixture {
    json: Json,
    rows: Vec<MinuteRow>,
    date: Date,
    today: Vec<(u32, Option<i64>)>,
    today_minutes: Vec<Option<f64>>,
}

fn session_rows(session: &Json) -> Vec<MinuteRow> {
    let date = parse_date(session["date"].as_str().unwrap()).unwrap();
    let values = session["values"].as_array().unwrap();
    let row = |(minute, value): (usize, &Json)| MinuteRow {
        date,
        minute: minute as u16,
        spot: None,
        atm_straddle: value.as_i64(),
        min_straddle: None,
        atm_iv: None,
    };
    values.iter().enumerate().map(row).collect()
}

fn fixture() -> Fixture {
    let text = std::fs::read_to_string(fixtures().join("spike/spike.json")).unwrap();
    let json: Json = serde_json::from_str(&text).unwrap();
    let values = |day: &Json| -> Vec<Option<f64>> {
        day.as_array().unwrap().iter().map(Json::as_f64).collect()
    };
    let sessions = json["earlier"].as_array().unwrap();
    let rows = sessions.iter().flat_map(session_rows).collect();
    let date = parse_date(json["today_date"].as_str().unwrap()).unwrap();
    let today = json["today"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| (pair[0].as_u64().unwrap() as u32, pair[1].as_i64()))
        .collect();
    let today_minutes = values(&json["today_minutes"]);
    Fixture {
        rows,
        date,
        today,
        today_minutes,
        json,
    }
}

fn rule(fixture: &Fixture, days: usize) -> SpikeRule {
    let seconds = |key: &str| fixture.json[key].as_u64().unwrap() as u32;
    SpikeRule {
        series: SERIES,
        window: seconds("window_seconds"),
        days,
        settle: seconds("settle_seconds"),
    }
}

fn tape(fixture: &Fixture, second: u32, value: Option<i64>) -> Tape {
    let mut tape = Tape::at(u64::from(second));
    tape.time = second;
    tape.straddles = value.map(|paise| vec![(ATM, paise)]).unwrap_or_default();
    tape.today = Some(fixture.date);
    tape.open = Some(OPEN);
    tape.minute_rows = fixture.rows.clone();
    tape.today_minutes = vec![(SERIES, fixture.today_minutes.clone())];
    tape.minutes = Some(fixture.json["minutes"].as_u64().unwrap() as u32);
    tape
}

fn sample(value: Option<i64>) -> Value {
    value.map_or(Value::Unknown, Value::Price)
}

fn near(found: Option<f64>, want: Option<f64>) -> bool {
    match (found, want) {
        (Some(found), Some(want)) => (found - want).abs() <= TOLERANCE * want.abs().max(1.0),
        (None, None) => true,
        _ => false,
    }
}

fn index_env() -> Env {
    let mut index = env();
    index.underlying = Underlying::Index;
    index
}

fn counted(fixture: &Fixture) -> Vec<Vec<Option<f64>>> {
    earlier_days(&fixture.rows, fixture.date, SERIES, 3, 375).unwrap()
}

#[test]
fn the_earlier_sessions_are_numpy_s_complete_ones_reaching_back_past_the_rest() {
    let fixture = fixture();
    let listed = fixture.json["counted"].as_array().unwrap();
    let values = |session: &Json| -> Vec<Option<f64>> {
        session["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(Json::as_f64)
            .collect()
    };
    let sessions = fixture.json["earlier"].as_array().unwrap();
    let want: Vec<Vec<Option<f64>>> = sessions
        .iter()
        .filter(|session| listed.contains(&session["date"]))
        .map(values)
        .collect();
    assert_eq!(want.len(), 3);
    assert_eq!(counted(&fixture), want);
}

#[test]
fn the_profile_is_numpy_s_least_squares_fit_of_the_earlier_sessions() {
    let fixture = fixture();
    let found = profile(&counted(&fixture), 375).unwrap();
    let want: Vec<f64> = fixture.json["profile"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect();
    assert_eq!(found.len(), want.len());
    for (minute, (found, want)) in found.iter().zip(&want).enumerate() {
        assert!(near(Some(*found), Some(*want)), "{minute}: {found} {want}");
    }
}

#[test]
fn a_profile_of_sessions_of_today_s_length_alone_is_as_it_was_before_spec_15() {
    let fixture = fixture();
    let listed = fixture.json["counted_full"].as_array().unwrap();
    let sessions = fixture.json["earlier"].as_array().unwrap();
    let full: Vec<Vec<Option<f64>>> = sessions
        .iter()
        .filter(|session| listed.contains(&session["date"]))
        .map(|session| {
            let values = session["values"].as_array().unwrap();
            values.iter().map(Json::as_f64).collect()
        })
        .collect();
    assert_eq!(full.len(), 3);
    assert!(full.iter().all(|values| values.len() == 375));
    let found = profile(&full, 375).unwrap();
    let want = fixture.json["profile_full"].as_array().unwrap();
    assert_eq!(found.len(), want.len());
    for (minute, (found, want)) in found.iter().zip(want).enumerate() {
        let want = want.as_f64();
        assert!(near(Some(*found), want), "{minute}: {found} {want:?}");
    }
}

#[test]
fn today_s_level_and_both_scores_are_numpy_s_at_every_checkpoint() {
    let fixture = fixture();
    let index = index_env();
    let text = |part: &str| format!(r#"spike("atm_straddle", 5m, 3, 10m).{part}"#);
    let mut up = compile(&text("up"), &index).unwrap().evaluator();
    let mut down = compile(&text("down"), &index).unwrap().evaluator();
    let mut level = Spike::new(rule(&fixture, 3), SpikePart::Up);
    let checks = fixture.json["scores"].as_array().unwrap();
    let mut checked = checks.iter().peekable();
    let mut known = 0;
    for (second, value) in &fixture.today {
        let tape = tape(&fixture, *second, *value);
        let ups = up.step(&tape, u64::from(*second)).number();
        let downs = down.step(&tape, u64::from(*second)).number();
        level.push(&sample(*value), u64::from(*second), &tape);
        let Some(check) = checked.next_if(|check| check["second"] == *second) else {
            continue;
        };
        assert!(
            near(level.level.value(), check["level"].as_f64()),
            "{second}"
        );
        assert!(near(ups, check["up"].as_f64()), "{second}: {ups:?} {check}");
        assert!(
            near(downs, check["down"].as_f64()),
            "{second}: {downs:?} {check}"
        );
        known += usize::from(ups.is_some());
    }
    assert!(checked.next().is_none());
    assert!(known > 900, "{known}");
}

#[test]
fn a_spike_is_unknown_before_settle_and_with_fewer_earlier_sessions_than_days() {
    let fixture = fixture();
    let mut short = Spike::new(rule(&fixture, 5), SpikePart::Up);
    let mut settling = Spike::new(rule(&fixture, 3), SpikePart::Up);
    for (second, value) in &fixture.today {
        let tape = tape(&fixture, *second, *value);
        let found = short.push(&sample(*value), u64::from(*second), &tape);
        assert_eq!(found, None, "{second}");
        let early = settling.push(&sample(*value), u64::from(*second), &tape);
        if *second < OPEN + 600 {
            assert_eq!(early, None, "{second}");
        }
    }
    assert!(settling.level.value().is_some());
}

#[test]
fn a_spike_settles_from_the_session_s_own_open_and_is_unknown_without_one() {
    let fixture = fixture();
    let later = OPEN + 3_600;
    let mut late = Spike::new(rule(&fixture, 3), SpikePart::Up);
    let mut usual = Spike::new(rule(&fixture, 3), SpikePart::Up);
    let mut unopened = Spike::new(rule(&fixture, 3), SpikePart::Up);
    let mut known_before = false;
    for (second, value) in &fixture.today {
        let mut tape = tape(&fixture, *second, *value);
        let found = usual.push(&sample(*value), u64::from(*second), &tape);
        known_before |= *second < later + 600 && found.is_some();
        tape.open = Some(later);
        let settled = late.push(&sample(*value), u64::from(*second), &tape);
        if *second < later + 600 {
            assert_eq!(settled, None, "{second}");
        } else {
            assert_eq!(settled, found, "{second}");
        }
        tape.open = None;
        let none = unopened.push(&sample(*value), u64::from(*second), &tape);
        assert_eq!(none, None, "{second}");
    }
    assert!(known_before);
}

#[test]
fn a_spike_reads_each_minute_once_and_only_after_it_has_completed() {
    let fixture = fixture();
    let mut state = Spike::new(rule(&fixture, 3), SpikePart::Down);
    let mut asked = Vec::new();
    for (second, value) in &fixture.today {
        let tape = tape(&fixture, *second, *value);
        state.push(&sample(*value), u64::from(*second), &tape);
        asked.extend(tape.asked.take());
    }
    for (minute, time) in &asked {
        assert!(OPEN + 60 * (minute + 1) <= *time, "{minute} at {time}");
    }
    let minutes: Vec<u32> = asked.iter().map(|(minute, _)| *minute).collect();
    let last = fixture.today.last().unwrap().0;
    assert_eq!(minutes, (0..(last - OPEN) / 60).collect::<Vec<u32>>());
}

#[test]
fn spike_reads_its_series_as_the_named_series_do() {
    let index = index_env();
    let compiled = |text: &str| compile(text, &index).unwrap();
    let spot = compiled(r#"spike("spot", 5m, 3, 10m).up > 2"#);
    assert_eq!(spot.sources(), [Source::Spot]);
    let both =
        |strike| [Side::Call, Side::Put].map(|side| Source::Option(OptionRef { strike, side }));
    let cheapest = compiled(r#"spike("min_straddle", 5m, 3, 10m).down > 2"#);
    assert_eq!(cheapest.named_sources(), both(Strike::Atm(0)));
    let iv = compiled(r#"spike("atm_iv", 5m, 3, 10m).up > 2"#);
    assert_eq!(iv.sources(), both(Strike::Atm(0)));
}

#[test]
fn spike_refuses_what_it_cannot_read() {
    let index = index_env();
    let refused = |text: &str, run: &Env| compile(text, run).err().unwrap_or_default();
    for (text, code) in [
        (r#"spike("vix", 5m, 3, 10m).up"#, E_EXPR_TYPE),
        (r#"spike("spot", 5m, 3, 10m).level"#, E_EXPR_TYPE),
        (r#"spike("spot", 5m, 3, 10m)"#, E_EXPR_TYPE),
        (r#"spike("spot", 5m, 3).up"#, E_EXPR_TYPE),
        (r#"spike("spot", 5, 3, 10m).up"#, E_INDICATOR_INPUT),
        (r#"spike("spot", 5m, 0, 10m).up"#, E_INDICATOR_INPUT),
        (r#"spike("spot", 5m, 3, 0s).up"#, E_INDICATOR_INPUT),
    ] {
        let errors = refused(text, &index);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert_eq!(errors[0].code, code, "{text}");
    }
    let on_a_stock = refused(r#"spike("spot", 5m, 3, 10m).up"#, &env());
    assert_eq!(on_a_stock.len(), 1);
    assert_eq!(on_a_stock[0].code, E_INDICATOR_INPUT);
    let mut ohlc = index_env();
    ohlc.data_mode = Some(crate::expr::DataMode::Ohlc);
    for series in ["spot", "atm_iv", "atm_straddle", "min_straddle"] {
        let text = format!(r#"spike("{series}", 5m, 3, 10m).up"#);
        assert!(refused(&text, &ohlc).is_empty(), "{series}");
    }
}
