import type { MiddleOf90, TurnPremium, TurnWay, TurnedPaths, WhatIfOffer, WhatIfSetting, WhatIfTurns } from '../api/types/whatif'
import { countText } from '../format/counts'
import { istTime } from '../format/time'
import { whyMissing } from './reasonWords'
import { STRADDLE, offeredContracts } from './useContract'

export const NOT_FORETOLD = 'Which of them comes is not foretold: these paths are picked by what they do later.'
export const TOO_FEW = 'Fewer than 100 such paths, so the count stands alone.'

const LEAST_PATHS = 100

interface WayWords {
  way: TurnWay
  name: string
  many: string
  one: string
  turn: string
}

export const WAYS: readonly WayWords[] = [
  { way: 'down_and_up', name: 'Fall hard and come back', many: 'fall hard and come back', one: 'falls hard and comes back', turn: 'low' },
  { way: 'up_and_down', name: 'Rise hard and fall back', many: 'rise hard and fall back', one: 'rises hard and falls back', turn: 'high' },
]

export function trustText({ marks }: WhatIfOffer) {
  if (marks.paths === true) {
    return null
  }
  return marks.paths === false ? 'These paths have not passed their test.' : 'Not tested yet: these paths have not been held against past days.'
}

export function countOf(count: number, of: number) {
  return `${countText(count)} of ${countText(of)}`
}

export function areEnough({ count }: TurnedPaths) {
  return count >= LEAST_PATHS
}

function isSettledAt(until: number, { day, expiry, closes_ts: closes }: WhatIfSetting) {
  return day === expiry && until >= closes
}

export function endName(until: number, setting: WhatIfSetting) {
  return isSettledAt(until, setting) ? 'the settlement' : istTime(until)
}

export function meaningText({ least_leg_percent: least, until_ts: until }: WhatIfTurns, setting: WhatIfSetting) {
  return `Hard is a move of ${least}% or more after the start, on a past day by its own India VIX; coming back takes back at least three quarters of it by ${endName(until, setting)}.`
}

export function eitherText({ on_the_paths: paths, on_past_days: past }: WhatIfTurns) {
  const drawn = countOf(paths.either_way, paths.down_and_up.of)
  return `${drawn} paths and ${countOf(past.either_way, past.down_and_up.of)} past days did one of the two.`
}

function whyApart(moves: readonly [paths: string, past: string], { on_the_paths: paths, on_past_days: past }: WhatIfTurns) {
  const [drawn, then] = moves.map(Number)
  const more = paths.either_way / paths.down_and_up.of - past.either_way / past.down_and_up.of
  if ((drawn - then) * more <= 0) {
    return ''
  }
  return `: ${drawn > then ? 'livelier paths turn more' : 'calmer paths turn less'} often, so the two counts do not contradict each other`
}

export function livelyText(turns: WhatIfTurns, setting: WhatIfSetting) {
  const { on_the_paths: paths = null, on_past_days: past = null } = turns.moves_beside_a_usual_day ?? {}
  if (paths === null || past === null) {
    return `How lively the paths are drawn beside the past days is unknown: ${whyMissing(turns.missing, 'moves_beside_a_usual_day')}.`
  }
  const moves = [paths.toFixed(2), past.toFixed(2)] as const
  return `Until ${endName(turns.until_ts, setting)} the paths move ${moves[0]} of a usual day by India VIX and the past days ${moves[1]} of theirs${whyApart(moves, turns)}.`
}

export function whenText({ turn_ts: turn }: TurnedPaths, name: string) {
  return turn === null
    ? `When the ${name} comes is unknown.`
    : `The ${name} comes at ${istTime(turn.middle_ts)} on the middle one of them, on 90 of 100 between ${istTime(turn.from_ts)} and ${istTime(turn.to_ts)}.`
}

export function whyNoPremiums({ premiums, missing }: WhatIfTurns, { marks }: WhatIfOffer): string | null {
  if (marks.after_a_turn === false) {
    return 'What a put and a call are worth after the turn is not shown: on past days volatility cooled in more ways than on the paths.'
  }
  if (marks.after_a_turn === null) {
    return 'What a put and a call are worth after the turn is not shown yet: how volatility cools after one has not been held against past days.'
  }
  return premiums === null ? `What a put and a call are worth after the turn is not known: ${whyMissing(missing, 'premiums')}.` : null
}

export interface TurnRow {
  contract: string
  now: number | null
  there: MiddleOf90 | null
  end: MiddleOf90 | null
}

export function turnRows(premiums: readonly TurnPremium[], way: TurnWay, setting: WhatIfSetting, shown: readonly string[]): TurnRow[] {
  return offeredContracts(setting, shown)
    .filter((contract) => contract !== STRADDLE)
    .map((contract) => {
      const found = premiums.find((each) => each.contract === contract && each.turns === way)
      return { contract, now: found?.now_paise ?? null, there: found?.at_the_turn ?? null, end: found?.at_the_end ?? null }
    })
}
