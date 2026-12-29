import type { BookKind, BookSide } from './book'

export interface Cause {
  code: string
  words: string
}
export interface LegCause extends Cause {
  leg: number | null
}
export interface Greeks {
  delta: number
  gamma: number
  theta: number
  vega: number
}
export interface PayoffLeg {
  leg: number
  kind: BookKind
  strike_paise: number | null
  expiry: string
  side: BookSide
  open_lots: number
  quantity: number
  entry_paise: number
  realised_paise: number | null
  iv: number | null
  iv_other_side?: boolean
  greeks: Greeks | null
  unknown: Cause | null
}
export interface PayoffBasis {
  forward_paise: number | null
  forward_from: string | null
  atm_iv: number | null
  rate: number | null
  risk_free_rate_id: number | null
  years: number | null
  iv_from: string | null
  expiry: string
  t0: string
  greeks: string
  pop: string
}
export interface Payoff {
  ts: number
  priced_ts: number | null
  horizon: string | null
  legs: PayoffLeg[]
  left_out: { leg: number; why: string }[]
  greeks: Greeks | null
  greeks_unknown: LegCause[]
  booked_paise: number | null
  spot_paise: number[] | null
  expiry_pnl_paise: number[] | null
  t0_pnl_paise: number[] | null
  t0_unknown: LegCause[]
  breakevens_paise: number[] | null
  max_profit_paise: number | null
  max_profit_unbounded: boolean | null
  max_loss_paise: number | null
  max_loss_unbounded: boolean | null
  risk_reward: number | null
  pop: number | null
  pop_unknown: Cause | null
  unknown: Cause | null
  basis: PayoffBasis
}
