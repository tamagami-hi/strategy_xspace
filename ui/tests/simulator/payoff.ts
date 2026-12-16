import type { Payoff } from '../../src/api/types/payoff'
import type { ReplayMargin } from '../../src/api/types/replay'
import { ATM, at } from '../replay/fixtures'
import { EXPIRY, bookOf, leg } from './page'

export const CALL = leg({ id: 1, entry_ts: at(60), ltp_paise: 9_000, mtm_paise: 76_050 })
export const PUT = leg({
  id: 2,
  instrument: { key: `OPT:NFO:NIFTY:${EXPIRY}:${ATM}:PE`, underlying: 'NIFTY', kind: 'PE', expiry: EXPIRY, strike_paise: ATM },
  key: `OPT:NFO:NIFTY:${EXPIRY}:${ATM}:PE`,
  entry_paise: 9_870,
  entry_ts: at(60),
  ltp_paise: 9_500,
  mtm_paise: 24_050,
})
export const STRADDLE = bookOf(60, [CALL, PUT])

const SPOTS = Array.from({ length: 201 }, (_, step) => 2_300_000 + step * 2_000)

export function payoffOf(overrides: Partial<Payoff> = {}): Payoff {
  return {
    ts: at(60),
    priced_ts: at(60),
    horizon: EXPIRY,
    legs: [
      { leg: 1, kind: 'CE', strike_paise: ATM, expiry: EXPIRY, side: 'sell', open_lots: 1, quantity: -65, entry_paise: 10_170, realised_paise: 0, iv: 0.121, greeks: { delta: -32.5, gamma: -0.026, theta: 455, vega: -1_105 }, unknown: null },
      { leg: 2, kind: 'PE', strike_paise: ATM, expiry: EXPIRY, side: 'sell', open_lots: 1, quantity: -65, entry_paise: 9_870, realised_paise: 0, iv: 0.118, greeks: { delta: 30.55, gamma: -0.0247, theta: 422.5, vega: -1_092 }, unknown: null },
    ],
    left_out: [],
    greeks: { delta: -1.95, gamma: -0.0507, theta: 877.5, vega: -2_197 },
    greeks_unknown: [],
    booked_paise: 0,
    spot_paise: SPOTS,
    expiry_pnl_paise: SPOTS.map((spot) => 1_302_600 - Math.abs(spot - ATM) * 65),
    t0_pnl_paise: SPOTS.map((spot) => 100_100 - Math.abs(spot - ATM) * 30),
    t0_unknown: [],
    breakevens_paise: [2_479_960, 2_520_040],
    max_profit_paise: 1_302_600,
    max_profit_unbounded: false,
    max_loss_paise: null,
    max_loss_unbounded: true,
    risk_reward: null,
    pop: 0.4637,
    pop_unknown: null,
    unknown: null,
    basis: {
      forward_paise: 2_502_000,
      forward_from: 'the chain',
      atm_iv: 0.12,
      rate: 0.065,
      risk_free_rate_id: 1,
      years: 0.0137,
      iv_from: 'the chain',
      expiry: 'expiry words',
      t0: 't0 words',
      greeks: 'greeks words',
      pop: 'pop words',
    },
    ...overrides,
  }
}

export const MARGIN: ReplayMargin = {
  ts: at(60),
  margin_paise: 22_450_000,
  span_paise: 18_000_000,
  elm_paise: 4_450_000,
  premium_paise: null,
  next_ts: null,
  files: ['nsccl.20261029.i1.spn'],
  prior_eod: false,
  partial: false,
  excludes: null,
  unknown: [],
}

export function payoffKey(include = '') {
  return `GET /api/v1/replays/r1/payoff?ts=${at(60)}${include}`
}

export const MARGIN_KEY = `GET /api/v1/replays/r1/margin?ts=${at(60)}`
