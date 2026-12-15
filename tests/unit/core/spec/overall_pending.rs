use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::spec::document::Document;
use crate::spec::ohlc_bench::{ABOVE, Bench, Judged, OPEN, PREMIUM, Priced, document, moment};
use serde_json::json;

fn stopped_call(overall_paise: i64) -> Document {
    let mut json = serde_json::to_value(document("09:15:00", "spot > 1", "spot > 99999")).unwrap();
    json["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 30 });
    json["overall_risk"] = json!({
        "stop_loss": { "type": "mtm", "value_paise": overall_paise },
        "check_on": { "type": "ltp" }
    });
    crate::backtest::support::read_only(&json)
}

type Filled = (u64, u16, FillReason);

struct Walked {
    fills: Vec<Filled>,
    stops: Vec<u64>,
}

fn walked(overall_paise: i64, sim: impl Fn(&Bench) -> Sim<'_>) -> Walked {
    let rising = [
        (ABOVE, 13_000),
        (ABOVE, 14_000),
        (ABOVE, 14_000),
        (ABOVE, 14_000),
    ];
    let minutes: [Priced; 2] = [[(ABOVE, PREMIUM); 4], rising];
    let bench = Bench::quoted(stopped_call(overall_paise), &minutes, 50);
    let mut strategy = bench.strategy(Judged::Seconds);
    let (mut sim, mut view) = (sim(&bench), bench.view());
    strategy.open_expressions(&mut view);
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
    }
    Walked {
        fills: sim
            .fills()
            .iter()
            .map(|fill| ((fill.ts / 1000) as u64 - OPEN, fill.leg, fill.reason))
            .collect(),
        stops: strategy
            .events()
            .iter()
            .filter(|event| event.kind == "overall_stop")
            .map(|event| (event.ts / 1000) as u64 - OPEN)
            .collect(),
    }
}

#[test]
fn a_priced_exit_not_yet_filled_keeps_its_leg_in_the_overall_mtm_at_its_mark() {
    let found = walked(-350_000, |bench| bench.sim());
    assert_eq!(found.stops, [75]);
    assert_eq!(
        found.fills,
        [
            (0, 0, FillReason::Entry),
            (0, 1, FillReason::Entry),
            (75, 0, FillReason::StopLoss),
            (75, 1, FillReason::OverallSl),
        ]
    );
}

#[test]
fn an_exit_waiting_out_its_delay_keeps_its_leg_in_the_overall_mtm_at_its_mark() {
    let found = walked(-500_000, |bench| bench.touch_sim(30));
    assert_eq!(found.stops, [90]);
    assert_eq!(
        found.fills,
        [
            (30, 0, FillReason::Entry),
            (30, 1, FillReason::Entry),
            (105, 0, FillReason::StopLoss),
            (120, 1, FillReason::OverallSl),
        ]
    );
}
