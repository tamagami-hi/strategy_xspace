export const EXAMPLE_A: unknown = {
  "schema_version": 1,
  "name": "NIFTY 09:20 short straddle, SL 25%, re-entry at cost once",
  "description": "Sell the ATM call and put at 09:20; each leg stops at +25%; a stopped leg re-enters once if its price comes back to its entry; everything exits at 15:15.",
  "kind": "builder",
  "underlying": {
    "type": "index",
    "name": "NIFTY"
  },
  "session": {
    "start": "09:15:00",
    "end": "15:30:00"
  },
  "strategy_type": {
    "type": "intraday"
  },
  "capital": {
    "source": "run"
  },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {
    "sl_pct": {
      "value": 25,
      "sweep": {
        "from": 15,
        "to": 40,
        "step": 5
      }
    }
  },
  "timing": {
    "entry": {
      "at": "09:20:00"
    },
    "exit_time": "15:15:00",
    "no_reentry_after": "14:30:00"
  },
  "filters": {
    "dte": [
      0,
      1,
      2,
      3,
      4,
      5,
      6
    ],
    "weekdays": null,
    "vix": null,
    "regimes": null,
    "excluded_dates": null
  },
  "legs": [
    {
      "id": "ce_short",
      "instrument": {
        "type": "option",
        "side": "CE"
      },
      "action": "sell",
      "lots": 1,
      "strike": {
        "type": "strike_type",
        "selection": "ATM"
      },
      "risk": {
        "stop_loss": {
          "type": "pct",
          "value": {
            "param": "sl_pct"
          }
        },
        "target": null,
        "trailing": null,
        "timed_trailing": null,
        "lock_and_trail": null,
        "check_on": {
          "type": "ltp"
        }
      },
      "reentry": {
        "on": "stop_loss",
        "type": "re_cost",
        "max_count": 1
      },
      "momentum": null,
      "on_stop_loss": {
        "open_lazy": []
      },
      "on_target": {
        "open_lazy": []
      }
    },
    {
      "id": "pe_short",
      "instrument": {
        "type": "option",
        "side": "PE"
      },
      "action": "sell",
      "lots": 1,
      "strike": {
        "type": "strike_type",
        "selection": "ATM"
      },
      "risk": {
        "stop_loss": {
          "type": "pct",
          "value": {
            "param": "sl_pct"
          }
        },
        "target": null,
        "trailing": null,
        "timed_trailing": null,
        "lock_and_trail": null,
        "check_on": {
          "type": "ltp"
        }
      },
      "reentry": {
        "on": "stop_loss",
        "type": "re_cost",
        "max_count": 1
      },
      "momentum": null,
      "on_stop_loss": {
        "open_lazy": []
      },
      "on_target": {
        "open_lazy": []
      }
    }
  ],
  "lazy_legs": [],
  "leg_settings": {
    "square_off": "partial",
    "trail_to_breakeven": null
  },
  "overall_risk": {
    "stop_loss": {
      "type": "mtm",
      "value_paise": -600000
    },
    "target": null,
    "trailing": null,
    "lock_and_trail": null,
    "daily_limits": null,
    "hybrid_stop_loss": null,
    "check_on": {
      "type": "ltp"
    }
  },
  "overall_reentry": null,
  "entry": {
    "type": "at_time"
  },
  "exit_conditions": [],
  "slippage": {
    "pct_of_premium": 0.5
  }
}

export const EXAMPLE_B: unknown = {
  "schema_version": 1,
  "name": "NIFTY futures EMA 9/21 on 5m, ATR stop",
  "description": "Buy one lot of the current NIFTY future when EMA 9 crosses above EMA 21 on 5-minute bars built from the seconds; stop at 2 ATR; exit on the cross back or at 15:15.",
  "kind": "builder",
  "underlying": {
    "type": "index",
    "name": "NIFTY"
  },
  "session": {
    "start": "09:15:00",
    "end": "15:30:00"
  },
  "strategy_type": {
    "type": "intraday"
  },
  "capital": {
    "source": "run"
  },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {
    "fast": {
      "value": 9
    },
    "slow": {
      "value": 21,
      "sweep": {
        "values": [
          21,
          34,
          55
        ]
      }
    },
    "atr_mult": {
      "value": 2,
      "sweep": {
        "from": 1.5,
        "to": 3,
        "step": 0.5
      }
    }
  },
  "timing": {
    "entry": {
      "between": [
        "09:45:00",
        "14:45:00"
      ]
    },
    "exit_time": "15:15:00",
    "no_reentry_after": "14:45:00"
  },
  "filters": {
    "dte": null,
    "weekdays": null,
    "vix": null,
    "regimes": null,
    "excluded_dates": null
  },
  "legs": [
    {
      "id": "fut_long",
      "instrument": {
        "type": "future",
        "slot": "current"
      },
      "action": "buy",
      "lots": 1,
      "strike": null,
      "risk": {
        "stop_loss": {
          "type": "expr_at_entry",
          "expr": "param(\"atr_mult\") * atr(bar(future(\"current\"), \"5m\"), 14)",
          "as": "points"
        },
        "target": null,
        "trailing": null,
        "timed_trailing": null,
        "lock_and_trail": null,
        "check_on": {
          "type": "ltp"
        }
      },
      "reentry": null,
      "momentum": null,
      "on_stop_loss": {
        "open_lazy": []
      },
      "on_target": {
        "open_lazy": []
      }
    }
  ],
  "lazy_legs": [],
  "leg_settings": {
    "square_off": "complete",
    "trail_to_breakeven": null
  },
  "overall_risk": null,
  "overall_reentry": null,
  "entry": {
    "type": "condition",
    "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_above ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))",
    "max_entries": 3
  },
  "exit_conditions": [
    {
      "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_below ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))",
      "exit": "all"
    }
  ],
  "slippage": {
    "pct_of_premium": null
  }
}
