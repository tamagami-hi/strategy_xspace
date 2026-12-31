import type { Horizon, ReadingAnswer, TimeAlone, WhatIfOffer, WhatIfSetting } from '../../src/api/types/whatif'
import type { WhatIfPartProps } from '../../src/whatif/part'
import { FIRST_SWITCHES } from '../../src/whatif/switches'
import { OFFER, PICTURE, READING, SETTING } from './answers'

export const THREE = SETTING.start_ts
export const MINUTE = 60_000
export const CLOSE = SETTING.closes_ts
export const OPENS = CLOSE - 375 * MINUTE
export const NEXT_MORNING = 1678938600000
export const EXPIRY = 1678960800000
export const REPLAY = 'r1'
export const STRIKES = [1_990_000, 1_995_000, 2_000_000, 2_005_000, 2_010_000]

const QUARTER: Horizon = { by: 'minutes', by_ts: THREE + 15 * MINUTE }

export const TIME: TimeAlone = {
  ts: THREE,
  price_paise: 6460,
  worth_now_paise: 1200,
  time_value_paise: 5260,
  takes: [
    { ...QUARTER, paise: 125 },
    { by: 'close', by_ts: CLOSE, paise: 250 },
    { by: 'next_morning', by_ts: NEXT_MORNING, paise: 2390 },
    { by: 'expiry', by_ts: EXPIRY, paise: 5260 },
  ],
  makes_good: [
    { ...QUARTER, up_paise: null, down_paise: -255 },
    { by: 'close', by_ts: CLOSE, up_paise: null, down_paise: -510 },
    { by: 'next_morning', by_ts: NEXT_MORNING, up_paise: null, down_paise: -4315 },
    { by: 'expiry', by_ts: EXPIRY, up_paise: null, down_paise: -5260 },
  ],
  if_nothing_moves: READING.time?.if_nothing_moves ?? [],
  part_so_far: { lower: 170, normal: 165, upper: 160, added: null, real: null },
  trusted: true,
  missing: { 'makes_good.up': 'no_such_move' },
}

export const TRUSTED: ReadingAnswer = { ...READING, time: TIME }

export const ON_EXPIRY: WhatIfSetting = { ...SETTING, expiry: SETTING.day, days_left: 0 }

export const EXPIRY_DAY_TIME: TimeAlone = {
  ...TIME,
  takes: [{ ...QUARTER, paise: 2100 }, { by: 'expiry', by_ts: CLOSE, paise: 5260 }],
  makes_good: [
    { ...QUARTER, up_paise: 6200, down_paise: -5800 },
    { by: 'expiry', by_ts: CLOSE, up_paise: 5260, down_paise: -5260 },
  ],
  missing: {},
}

export const PROVEN: WhatIfOffer = { ...OFFER, marks: { ...OFFER.marks, paths: true, prices: true, after_a_fast_move: true, after_a_turn: true } }

export function partProps(changed: Partial<WhatIfPartProps> = {}): WhatIfPartProps {
  return {
    session: { id: REPLAY, underlying: 'NIFTY', date: SETTING.day, grid: { first_ts: OPENS + MINUTE, last_ts: CLOSE }, chain: { strikes: STRIKES } } as WhatIfPartProps['session'],
    offer: OFFER,
    setting: SETTING,
    live: null,
    picture: PICTURE,
    position: THREE,
    shown: ['spot', 'atm_straddle'],
    charts: [],
    switches: FIRST_SWITCHES,
    asking: false,
    refused: null,
    onAsk: () => undefined,
    onSwitches: () => undefined,
    onChart: () => undefined,
    ...changed,
  }
}

export function readingPath(contract: string, ts: number, version = PICTURE.version) {
  return `/api/v1/replays/${REPLAY}/what-if/reading?line=normal&ts=${ts}&contract=${encodeURIComponent(contract)}&version=${version}`
}
