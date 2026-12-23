use super::ground::{Asked, Ground, bytes_of, folders, trials};
use super::{refused, walk_groups};
use crate::backtest::candle_trials::Told;
use crate::backtest::candle_walk::{CANDLE_DAY_STATE_BYTES, candle_wave_size};
use crate::backtest::days::Simulated;
use crate::backtest::groups::grouped_by;
use crate::backtest::hybrid::Prefer;
use crate::backtest::hybrid_walk::hybrid_key;
use crate::backtest::input::RunInput;
use crate::backtest::ohlc_support::{entering_on, spiked};
use crate::backtest::support::{Bench, edited, fields, read_only};
use crate::results::equity::{EquityCurve, EquityPoint};
use crate::spec::document::Document;
use crate::spec::values::ParamValues;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::macros::date;
use time::{Date, Month};

const SESSION_SECONDS: i64 = 390 * 60;

fn on(condition: &str) -> Document {
    read_only(&entering_on(condition))
}

fn under_banknifty_s_vix() -> Document {
    let mut spec = entering_on("spot > 0");
    spec["filters"]["vix"] =
        json!({ "op": "above", "value_x100": 1, "at": "day_open", "origin": "BANKNIFTY" });
    read_only(&spec)
}

#[test]
fn hybrid_trials_on_different_sources_walk_apart_and_equal_their_own_runs() {
    let ground = Ground::new();
    let documents = [
        on("time >= 09:30:00 and spot > 0"),
        on(r#"time >= 09:30:00 and bar(option("strike:25000", "CE"), "1m").volume >= 0"#),
        spiked(1),
        on(r#"spot >= ema(bar(option("strike:25000", "PE"), "5m").close, 3)"#),
        under_banknifty_s_vix(),
        on("time >= 10:30:00 and spot > 0"),
    ];
    let own = ParamValues::new();
    for prefer in Prefer::ALL {
        let asked = Asked::of(&documents[0], prefer);
        let written = folders(documents.len());
        let scratch = tempdir().unwrap();
        let (places, _) = ground.walked(asked, scratch.path(), |input, hybrid, extras| {
            let checked: Vec<Document> = documents
                .iter()
                .map(|document| {
                    let one = RunInput { document, ..*input };
                    refused(&one, hybrid, extras.accepted).unwrap()
                })
                .collect();
            let groups =
                grouped_by(&checked, |applied| hybrid_key(input, hybrid, applied)).unwrap();
            let values = vec![own.clone(); documents.len()];
            let trials = trials(&values, &written);
            let told: Told<'_> = (&mut |_| {}, &mut |_, _| {});
            let quiet = AtomicBool::new(false);
            walk_groups(input, hybrid, extras, (&checked, &trials), 2, told, &quiet).unwrap();
            groups
                .into_iter()
                .map(|(_, places)| places)
                .collect::<Vec<_>>()
        });
        for (document, folder) in documents.iter().zip(&written) {
            let (alone, _) = ground.alone(Asked::of(document, prefer), &own);
            let named = &document.name;
            assert!(
                bytes_of(folder.path()) == bytes_of(alone.path()),
                "{prefer:?} {named}"
            );
        }
        assert_eq!(places, [vec![0, 5], vec![1], vec![2], vec![3], vec![4]]);
    }
}

fn held(simulated: &Simulated) -> usize {
    let events = simulated.events.iter();
    let texts = events.map(|event| event.kind.len() + event.detail.len());
    size_of_val(simulated.fills.as_slice())
        + size_of_val(simulated.trades.as_slice())
        + size_of_val(simulated.days.as_slice())
        + size_of_val(simulated.events.as_slice())
        + texts.sum::<usize>()
        + size_of_val(simulated.path.as_slice())
        + size_of_val(simulated.entry_ivs.as_slice())
}

fn reentering() -> Document {
    edited(|json| {
        let legs = json["legs"].as_array().unwrap().clone();
        let mut four = Vec::new();
        for prefix in ["a", "b"] {
            for leg in &legs {
                let mut leg = leg.clone();
                leg["id"] = Value::from(format!("{prefix}_{}", leg["id"].as_str().unwrap()));
                leg["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 20 });
                four.push(leg);
            }
        }
        json["legs"] = Value::from(four);
        json["overall_reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 10 });
    })
}

fn full_session_curve() -> usize {
    let mut curve = EquityCurve::default();
    let day = date!(2026 - 12 - 07);
    for second in 0..SESSION_SECONDS {
        let point = EquityPoint {
            ts: second * 1_000,
            date: day,
            realised: 0,
            unrealised: second,
            equity: second,
            open_positions: 2,
        };
        curve.push(point, false);
    }
    size_of_val(curve.finish().0.as_slice())
}

#[test]
fn a_per_second_day_s_rows_fit_the_state_a_hybrid_wave_charges_a_day() {
    let bench = Bench::examples();
    let days = [19, 20, 21, 22, 23, 26, 28];
    let kept = days.map(|day| {
        let day = Date::from_calendar_date(2026, Month::October, day).unwrap();
        held(&bench.simulate(&reentering(), fields(day, day), None))
    });
    let rows = kept.into_iter().max().unwrap() + full_session_curve();
    let as_a_vec_grows = 2 * rows;
    assert!(as_a_vec_grows <= CANDLE_DAY_STATE_BYTES, "{as_a_vec_grows}");
    assert_eq!(
        [1, 6].map(|threads| candle_wave_size(8, threads, 142)),
        [6, 6]
    );
}
