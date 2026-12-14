import type { Named } from '../../format/instrument'
import type { Metric } from '../types'

export interface SlippageFigures {
  fills: number
  slippage_paise: number | null
  spread_paise: number | null
  delay_paise: number | null
  premium_paise: number
  share_of_premium: number | null
  percentage_paise: number | null
}

export interface SlippageLeg extends SlippageFigures {
  leg: number
  side: 'buy' | 'sell'
}

export interface SlippageHour extends SlippageFigures {
  hour: number
}

export interface SlippageBin {
  from_paise: number
  to_paise: number
  fills: number
}

export interface SlippageWorst {
  fill_id: number
  trade_id: number | null
  date: string
  ts: number
  leg: number
  side: 'buy' | 'sell'
  opens: boolean
  security_id: number
  quantity: number
  fill_price_paise: number
  decision_ltp_paise: number | null
  decision_touch_paise: number | null
  slippage_paise: number
  spread_paise: number | null
  delay_paise: number | null
  share_of_premium: number | null
  instrument: Named | null
}

export interface SlippageParts {
  spread: Metric
  delay: Metric
}

export interface SlippageSplit {
  total: SlippageParts
  per_trade: SlippageParts
  per_fill: SlippageParts
  entries: SlippageParts
  exits: SlippageParts
}

export interface SlippageAnalysis {
  total: Metric
  per_trade: Metric
  per_fill: Metric
  entries: Metric
  exits: Metric
  share_of_premium: Metric
  percentage: Metric
  percentage_entries: Metric
  percentage_exits: Metric
  split: SlippageSplit
  unknown_fills: number
  unknown_trades: number
  by_leg: SlippageLeg[]
  by_hour: SlippageHour[]
  distribution: {
    n: number
    min_paise: number | null
    p25_paise: number | null
    median_paise: number | null
    p75_paise: number | null
    p95_paise: number | null
    max_paise: number | null
    bins: SlippageBin[]
  }
  worst: SlippageWorst[]
  fill_delays: { seconds: number; fills: number }[]
  past_displayed: Metric
  crossed_touches: number
  labels: string[]
}
