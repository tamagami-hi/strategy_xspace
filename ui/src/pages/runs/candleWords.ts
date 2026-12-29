export const CANDLE_SETTINGS: readonly (readonly [string, string])[] = [
  [
    'Bar timeframe',
    'How much time one bar holds. Every bar is walked as four prices, its open, its two extremes and its close, so on longer bars the strategy looks at the market less often.',
  ],
  [
    'Candle path',
    "Which extreme of a bar comes first, since a candle does not say. Adverse takes the order that is worse for the trade. Low first and high first mean the index's: on low first a call meets its low first, a put its high.",
  ],
  [
    'Candle slippage',
    'Every purchase fills this much higher and every sale this much lower, per unit, then rounded to the next tick against you. A sale never goes below one tick, 5 paise on an index option.',
  ],
  [
    'IV form',
    "The volatility that atm_iv reads. Also for a strategy that never reads it, it decides how often an entry rule is looked at: at all four prices of a bar, or once at the bar's close, as each choice says. A strategy that picks its strikes by delta or decides on bars looks once a bar with any of them.",
  ],
  ['Delta', "What a strike picked by delta and a stop or target by delta read, at each bar's close."],
  [
    'IV kept at each entry',
    "The ATM volatility written down beside every entry. The results hold it against how much the market then moved, volatility sold less volatility that came. FYERS' own is read from the last bar that had closed. No trade, fill or profit changes with it.",
  ],
]
export const NOT_CHOSEN = 'The first four are not chosen for you.'
export const FYERS_IV_WARNING =
  "On expiry days before 2025 FYERS' IV is far too low, the more so the later in the day, and a rule on atm_iv reads it as it is. Ours is worked out from the close on every day. FYERS' delta is not touched by this."
export const FYERS_ENTRY_IV_WARNING =
  "On expiry days before 2025 FYERS' IV is far too low, the more so the later in the day, so the volatility sold reads too low in the results of those days. Ours is worked out at the entry itself on every day."
