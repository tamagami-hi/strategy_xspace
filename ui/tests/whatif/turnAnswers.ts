import type { MiddleOf90, Missing, PictureAnswer, TurnPremium, TurnWay, WhatIfTurns } from '../../src/api/types/whatif'
import { PICTURE } from './answers'
import { MINUTE, THREE } from './timeAnswers'

export const UNTIL = THREE + 15 * MINUTE

function around(middle: number): MiddleOf90 {
  return { middle_paise: middle, from_paise: middle - 1500, to_paise: middle + 2500 }
}

function premium(contract: string, turns: TurnWay, now: number, there: number, end: number): TurnPremium {
  return { contract, turns, now_paise: now, at_the_turn: around(there), at_the_end: around(end) }
}

export const PREMIUMS: readonly TurnPremium[] = [
  premium('pe:1990000', 'down_and_up', 2700, 6400, 2100),
  premium('pe:2000000', 'down_and_up', 6460, 12_300, 5200),
  premium('ce:2000000', 'down_and_up', 6915, 3100, 6300),
  premium('pe:1990000', 'up_and_down', 2700, 1900, 2200),
  premium('pe:2000000', 'up_and_down', 6460, 3050, 5900),
  premium('ce:2000000', 'up_and_down', 6915, 12_850, 5600),
]

export const MANY: WhatIfTurns = {
  until_ts: UNTIL,
  least_leg_percent: 0.65,
  on_the_paths: {
    down_and_up: { count: 214, of: 2000, turn_ts: { middle_ts: THREE + 6 * MINUTE, from_ts: THREE + 2 * MINUTE, to_ts: THREE + 11 * MINUTE } },
    up_and_down: { count: 187, of: 2000, turn_ts: { middle_ts: THREE + 7 * MINUTE, from_ts: THREE + 3 * MINUTE, to_ts: THREE + 12 * MINUTE } },
    either_way: 396,
  },
  on_past_days: { down_and_up: { count: 11, of: 151 }, up_and_down: { count: 8, of: 151 }, either_way: 17 },
  moves_beside_a_usual_day: { on_the_paths: 0.9, on_past_days: 0.7 },
  premiums: PREMIUMS,
  missing: {},
}

export function pictureOf(turns: WhatIfTurns | null, missing: Missing = {}): PictureAnswer {
  return { ...PICTURE, turns, missing }
}
