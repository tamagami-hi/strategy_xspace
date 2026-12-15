use crate::spec::document::Document;
use crate::spec::ohlc_bench::{ABOVE, Bench, Judged, OPEN, PREMIUM, Priced, document, moment};
use serde_json::{Value, json};

fn guarded(check_on: &str) -> Document {
    let mut json = serde_json::to_value(document("09:15:00", "spot > 1", "spot > 99999")).unwrap();
    json["overall_risk"] = json!({
        "stop_loss": { "type": "mtm", "value_paise": -500_000_000 },
        "check_on": { "type": check_on }
    });
    crate::backtest::support::read_only(&json)
}

fn walked(document: Document, minutes: &[Priced]) -> Vec<(u64, String, Value)> {
    let bench = Bench::new(document, minutes);
    let mut strategy = bench.strategy(Judged::Seconds);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    strategy.open_expressions(&mut view);
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
    }
    strategy
        .events()
        .iter()
        .filter(|event| event.kind.starts_with("overall_risk"))
        .map(|event| {
            let detail = serde_json::from_str(&event.detail).unwrap();
            ((event.ts / 1000) as u64, event.kind.clone(), detail)
        })
        .collect()
}

#[test]
fn a_leg_with_no_price_suspends_the_overall_risk_once_and_its_price_resumes_it() {
    let priced = [(ABOVE, PREMIUM); 4];
    let unpriced = [(ABOVE, 0); 4];
    let events = walked(guarded("ltp"), &[priced, unpriced, priced]);
    let legs = json!({ "check_on": { "type": "ltp" }, "legs": ["ce_short", "pe_short"] });
    assert_eq!(
        events,
        [
            (OPEN + 75, "overall_risk_suspended".to_string(), legs),
            (
                OPEN + 135,
                "overall_risk_resumed".to_string(),
                json!({ "seconds": 60 })
            ),
        ]
    );
}

#[test]
fn a_price_known_throughout_suspends_nothing() {
    let priced = [(ABOVE, PREMIUM); 4];
    assert_eq!(walked(guarded("ltp"), &[priced, priced]), []);
}

#[path = "overall_pending.rs"]
mod pending;
