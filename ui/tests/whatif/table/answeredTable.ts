import type { TableAnswer, WorthRow } from '../../../src/api/types/whatifTable'

export const NOW = 1678867200000
export const MINUTE = 60_000
const NEEDS = [
  { way: 'below', paise: null, missing: 'level_not_judged_yet' },
  { way: 'above', paise: null, missing: 'level_not_judged_yet' },
] as const
const NONE = [null, null, null, null, null, null, null, null, null]
const PRICE = 16_240
const INDEX = [7980, 4850, 2290, 560, -160, 195, 1560, 3820, 6775]
const TIMED = [-265, -285, -300, -310, -310, -305, -295, -280, -265]
const HOT = [-65, -30, 10, 50, 65, 50, 25, -5, -40]

export function rowOf(more: Partial<WorthRow> = {}): WorthRow {
  return {
    is_settlement: false,
    ts: NOW + 30 * MINUTE,
    minutes: 30,
    times: null,
    iv: 0.132015,
    paise: INDEX.map((part, at) => PRICE + part + TIMED[at] + HOT[at]),
    index_paise: INDEX,
    time_paise: TIMED,
    volatility_paise: HOT,
    missing: NONE,
    needs: NEEDS,
    ...more,
  }
}

function ahead(minutes: number) {
  return rowOf({ minutes, ts: NOW + minutes * MINUTE })
}

export const OF_NOW = rowOf({ minutes: 0, ts: NOW, time_paise: INDEX.map(() => 0), paise: INDEX.map((part, at) => PRICE + part + HOT[at]) })
export const SETTLEMENT = rowOf({ is_settlement: true, minutes: null, iv: null, ts: Date.parse('2023-03-16T15:30:00+05:30') })

export const TABLE: TableAnswer = {
  version: 1,
  minute_ts: NOW,
  contract: 'straddle:2000000',
  strike_paise: 2_000_000,
  days_left: 1,
  lot_units: 50,
  now: { ts: NOW, index_paise: 2_000_455, price_paise: PRICE, price_is: 'traded', last_trade_paise: PRICE, iv: 0.131402 },
  wanted_paise: 18_890,
  highest: { paise: 18_890, ts: 1678853820000 },
  higher_before_half_past_nine: null,
  levels_paise: [1_980_000, 1_985_000, 1_990_000, 1_995_000, 2_000_000, 2_005_000, 2_010_000, 2_015_000, 2_020_000],
  nearest: 4,
  rows: [OF_NOW, ahead(15), ahead(30), ahead(60), ahead(90), SETTLEMENT],
  missing: null,
}
