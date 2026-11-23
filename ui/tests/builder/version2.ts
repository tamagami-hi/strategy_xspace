export const VERSION_2 = {
  "capital": {
    "source": "run"
  },
  "description": "",
  "entry": {
    "type": "at_time"
  },
  "exit_conditions": [],
  "filters": {
    "dte": [
      0,
      1
    ],
    "excluded_dates": null,
    "regimes": null,
    "vix": {
      "at": "entry",
      "op": "above",
      "value_x100": 1200
    },
    "weekdays": null
  },
  "kind": "builder",
  "lazy_legs": [],
  "leg_settings": {
    "square_off": "partial",
    "trail_to_breakeven": null
  },
  "legs": [
    {
      "action": "sell",
      "id": "ce_short",
      "instrument": {
        "side": "CE",
        "type": "option"
      },
      "lots": 1,
      "momentum": null,
      "on_stop_loss": {
        "open_lazy": []
      },
      "on_target": {
        "open_lazy": []
      },
      "reentry": {
        "max_count": 1,
        "on": "stop_loss",
        "type": "re_cost"
      },
      "risk": {
        "check_on": {
          "type": "ltp"
        },
        "lock_and_trail": null,
        "stop_loss": {
          "type": "pct",
          "value": 75
        },
        "target": null,
        "timed_trailing": null,
        "trailing": null
      },
      "strike": {
        "selection": "ATM",
        "type": "strike_type"
      }
    },
    {
      "action": "sell",
      "id": "pe_short",
      "instrument": {
        "side": "PE",
        "type": "option"
      },
      "lots": 1,
      "momentum": null,
      "on_stop_loss": {
        "open_lazy": []
      },
      "on_target": {
        "open_lazy": []
      },
      "reentry": {
        "max_count": 1,
        "on": "stop_loss",
        "type": "re_cost"
      },
      "risk": {
        "check_on": {
          "type": "ltp"
        },
        "lock_and_trail": null,
        "stop_loss": {
          "type": "pct",
          "value": 75
        },
        "target": null,
        "timed_trailing": null,
        "trailing": null
      },
      "strike": {
        "selection": "ATM",
        "type": "strike_type"
      }
    },
    {
      "action": "buy",
      "id": "leg_3",
      "instrument": {
        "side": "CE",
        "type": "option"
      },
      "lots": 1,
      "momentum": null,
      "on_stop_loss": {
        "open_lazy": []
      },
      "on_target": {
        "open_lazy": []
      },
      "reentry": {
        "max_count": 1,
        "on": "stop_loss",
        "type": "re_cost"
      },
      "risk": {
        "check_on": {
          "type": "ltp"
        },
        "lock_and_trail": null,
        "stop_loss": {
          "type": "pct",
          "value": 25
        },
        "target": null,
        "timed_trailing": null,
        "trailing": null
      },
      "strike": {
        "target_paise": 500,
        "type": "closest_premium"
      }
    },
    {
      "action": "buy",
      "id": "leg_4",
      "instrument": {
        "side": "PE",
        "type": "option"
      },
      "lots": 1,
      "momentum": null,
      "on_stop_loss": {
        "open_lazy": []
      },
      "on_target": {
        "open_lazy": []
      },
      "reentry": {
        "max_count": 1,
        "on": "stop_loss",
        "type": "re_cost"
      },
      "risk": {
        "check_on": {
          "type": "ltp"
        },
        "lock_and_trail": null,
        "stop_loss": {
          "type": "pct",
          "value": 25
        },
        "target": null,
        "timed_trailing": null,
        "trailing": null
      },
      "strike": {
        "target_paise": 500,
        "type": "closest_premium"
      }
    }
  ],
  "name": "NIFTY 09:20 short straddle",
  "on_unresolved_leg": "skip_day",
  "overall_reentry": null,
  "overall_risk": {
    "check_on": {
      "type": "ltp"
    },
    "daily_limits": null,
    "hybrid_stop_loss": null,
    "lock_and_trail": null,
    "stop_loss": {
      "type": "premium_pct",
      "value": 100
    },
    "target": null,
    "trailing": null
  },
  "parameters": {},
  "ruin_level": 0.3,
  "schema_version": 1,
  "selection_price": "ltp",
  "session": {
    "end": "15:30:00",
    "start": "09:15:00"
  },
  "slippage": {
    "pct_of_premium": 0
  },
  "strategy_type": {
    "type": "intraday"
  },
  "timing": {
    "entry": {
      "at": "09:16:00"
    },
    "exit_time": "14:59:00",
    "no_reentry_after": "14:30:00"
  },
  "underlying": {
    "name": "NIFTY",
    "type": "index"
  }
}
