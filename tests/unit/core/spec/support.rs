use crate::spec::validate::{Validation, validate};
use serde_json::Value;

pub const EXAMPLE_A: &str = r#"{
  "schema_version": 1,
  "name": "NIFTY 09:20 short straddle, SL 25%, re-entry at cost once",
  "description": "Sell the ATM call and put at 09:20; each leg stops at +25%; a stopped leg re-enters once if its price comes back to its entry; everything exits at 15:15.",
  "kind": "builder",
  "underlying": { "type": "index", "name": "NIFTY" },
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "strategy_type": { "type": "intraday" },
  "capital": { "source": "run" },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {
    "sl_pct": { "value": 25, "sweep": { "from": 15, "to": 40, "step": 5 } }
  },
  "timing": {
    "entry": { "at": "09:20:00" },
    "exit_time": "15:15:00",
    "no_reentry_after": "14:30:00"
  },
  "filters": {
    "dte": [0, 1, 2, 3, 4, 5, 6],
    "weekdays": null,
    "vix": null,
    "regimes": null,
    "excluded_dates": null
  },
  "legs": [
    {
      "id": "ce_short",
      "instrument": { "type": "option", "side": "CE" },
      "action": "sell",
      "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": {
        "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } },
        "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
        "check_on": { "type": "ltp" }
      },
      "reentry": { "on": "stop_loss", "type": "re_cost", "max_count": 1 },
      "momentum": null,
      "on_stop_loss": { "open_lazy": [] },
      "on_target": { "open_lazy": [] }
    },
    {
      "id": "pe_short",
      "instrument": { "type": "option", "side": "PE" },
      "action": "sell",
      "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": {
        "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } },
        "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
        "check_on": { "type": "ltp" }
      },
      "reentry": { "on": "stop_loss", "type": "re_cost", "max_count": 1 },
      "momentum": null,
      "on_stop_loss": { "open_lazy": [] },
      "on_target": { "open_lazy": [] }
    }
  ],
  "lazy_legs": [],
  "leg_settings": { "square_off": "partial", "trail_to_breakeven": null },
  "overall_risk": {
    "stop_loss": { "type": "mtm", "value_paise": -600000 },
    "target": null, "trailing": null, "lock_and_trail": null,
    "daily_limits": null, "hybrid_stop_loss": null,
    "check_on": { "type": "ltp" }
  },
  "overall_reentry": null,
  "entry": { "type": "at_time" },
  "exit_conditions": [],
  "slippage": { "pct_of_premium": 0.5 }
}"#;

pub fn example_a() -> Value {
    serde_json::from_str(EXAMPLE_A).unwrap()
}

pub fn edited(edit: impl FnOnce(&mut Value)) -> Validation {
    let mut document = example_a();
    edit(&mut document);
    validate(&serde_json::to_string(&document).unwrap())
}

pub fn codes(validation: &Validation) -> Vec<(String, String)> {
    validation
        .issues
        .iter()
        .map(|issue| (issue.code.to_string(), issue.path.clone()))
        .collect()
}

pub fn found(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}
