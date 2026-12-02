import { type LegDraft, leg, straddle, toDocument } from '../../src/builder/draft'

export const PUT_ENTRY =
  'spike("atm_iv", 5m, 20, 5m).up >= 2 and spot < ago(spot, 15m) and straddle("atm") > straddle_vwap("atm") and time < 14:30:00'
export const CALL_ENTRY =
  'spike("atm_iv", 5m, 20, 5m).up >= 2 and spot > ago(spot, 2m) and straddle("atm") > straddle_vwap("atm") and time < 14:30:00'
export const LADDER =
  'straddle("atm") crosses_above first_known(ema(straddle("atm"), 5340), ema(straddle("atm"), 3300), ema(straddle("atm"), 2040), ' +
  'ema(straddle("atm"), 1260), ema(straddle("atm"), 780), ema(straddle("atm"), 480))'

function bare(id: string, side: 'CE' | 'PE', action: LegDraft['action'], strike: LegDraft['strike']): LegDraft {
  return { ...leg(id, side), action, strike, steps: strike === 'OTM' ? '4' : '1', stopKind: 'none', stopValue: '' }
}

const BASE = toDocument({
  ...straddle(),
  name: 'the spike put and its call',
  entry: 'between',
  from: '09:20:00',
  to: '15:00:00',
  exitTime: '15:10:00',
  overallStopKind: 'premium_pct',
  overallStop: '50',
  slippage: '0.5',
  legs: [bare('pe_short', 'PE', 'sell', 'ATM'), bare('pe_hedge', 'PE', 'buy', 'OTM'), bare('ce_short', 'CE', 'sell', 'ATM'), bare('ce_hedge', 'CE', 'buy', 'OTM')],
})

const SIDES = [
  { expr: PUT_ENTRY, open: ['pe_short', 'pe_hedge'] },
  { expr: CALL_ENTRY, open: ['ce_short', 'ce_hedge'] },
]

export const SPIKE_PAIR = {
  ...BASE,
  entry: {
    type: 'condition_sides',
    max_entries: 2,
    books: 'per_side',
    sides: [{ ...SIDES[0], max_entries: 1, exit_conditions: [{ expr: LADDER, exit: 'all' }] }, { ...SIDES[1], max_entries: 1 }],
  },
}

export const PER_SIDE_BARE = { ...BASE, entry: { type: 'condition_sides', max_entries: 2, books: 'per_side', sides: SIDES } }

export const NO_BOOKS = { ...BASE, entry: { type: 'condition_sides', max_entries: 2, sides: SIDES } }
