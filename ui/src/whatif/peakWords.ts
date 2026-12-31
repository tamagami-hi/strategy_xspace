import type { Missing, PeakSince, WhatIfSetting, WorthAtTheLevel } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { strikeText } from '../format/strike'
import { istDate, istTime } from '../format/time'
import { known } from '../format/unknown'
import { whyMissing } from './reasonWords'
import { onDay, pointsText } from './timeWords'
import { isStraddle, strikeOf } from './useContract'

const BACK_BY_TIME = 'worth_at_the_peak_s_level.by_time_paise'

type Went = NonNullable<PeakSince['went']>
type Verb = 'fall' | 'rise'

export const SPREAD = 'Before the spread: a buyer gets the bid, a seller pays the ask, and after a shock they stand further apart.'

interface Force {
  key: keyof Went
  name: string
  lost: string
  gained: string
}

const PARTS: readonly Force[] = [
  { key: 'index_paise', name: 'the index', lost: 'the index came back', gained: 'the index went further' },
  { key: 'time_paise', name: 'time', lost: 'time passed', gained: 'time added to it' },
  { key: 'cooled_paise', name: 'volatility', lost: 'volatility cooled', gained: 'volatility rose' },
]

const LEVEL = 'level_to_see_it_again'

export function whyWithheld({ way, missing }: PeakSince, contract: string): string | null {
  const reason = missing[LEVEL]
  const moves = way === 'fall' ? 'falls' : 'rises'
  if (reason === 'peak_failed') {
    return `What it takes to see the peak again is not shown: after fast ${moves} the real premiums did not follow the rule.`
  }
  if (reason !== 'peak_not_judged_yet') {
    return null
  }
  return isStraddle(contract)
    ? 'What it takes to see the peak again is not shown: no straddle has been held against real premiums after a fast move.'
    : `What it takes to see the peak again is not shown yet: it has not been held against real premiums after fast ${moves}.`
}

function isOutOfReach({ level_to_see_it_again_paise: level, missing }: PeakSince) {
  return level === null && missing[LEVEL] === 'out_of_reach'
}

function takesNow(peak: PeakSince) {
  const { level_to_see_it_again_paise: level, moves_still_paise: still, measured_as_far_percent: far } = peak
  if (still === 0) {
    return 'It stands at that price now.'
  }
  if (level !== null) {
    return `To be worth that again now, the index must be at ${strikeText(level)}.`
  }
  if (isOutOfReach(peak)) {
    return `More than ${far}% away, further than the rule was measured.`
  }
  return `The level it takes now is not known: ${whyMissing(peak.missing, LEVEL)}.`
}

export function peakText(peak: PeakSince) {
  const { way, highest } = peak
  const then = highest.spot_paise === null ? 'the index then unknown' : `with the index at ${strikeText(highest.spot_paise)}`
  return `Its highest price since the ${way} began: ${known(highest.paise, formatRupees)} at ${istTime(highest.ts)}, ${then}. ${takesNow(peak)}`
}

export function dayText({ highest, days_highest: day }: PeakSince) {
  if (day.paise === null || day.ts === null) {
    return "The day's highest price is unknown."
  }
  return day.ts === highest.ts && day.paise === highest.paise
    ? "It is the day's highest price too."
    : `The day's highest price: ${formatRupees(day.paise)} at ${istTime(day.ts)}.`
}

export function wasAtTheMoney({ highest }: PeakSince, contract: string, setting: Pick<WhatIfSetting, 'strikes'>) {
  const strike = strikeOf(contract, setting)
  const { step_paise: step } = setting.strikes
  return strike !== null && step !== null && highest.spot_paise !== null && Math.abs(highest.spot_paise - strike) <= step / 2
}

function moveStill(peak: PeakSince): { verb: Verb; far: string; other: string } | null {
  const { moves_still_paise: still, measured_as_far_percent: far, way } = peak
  if (still !== null && still !== 0) {
    return { verb: still < 0 ? 'fall' : 'rise', far: pointsText(still), other: 'another ' }
  }
  return isOutOfReach(peak) ? { verb: way, far: `more than ${far}%`, other: '' } : null
}

export function buyerText(peak: PeakSince) {
  const move = moveStill(peak)
  return move && `For ${known(peak.highest.paise, formatRupees)} the index must ${move.verb} ${move.other}${move.far} from here.`
}

export function goneSince({ went }: PeakSince) {
  const parts = went === null ? [] : PARTS.map(({ key }) => went[key])
  return parts.length === 0 || parts.includes(null) ? null : -parts.reduce<number>((sum, part) => sum + (part ?? 0), 0)
}

export function sellerText(peak: PeakSince) {
  const move = moveStill(peak)
  const gone = goneSince(peak)
  if (move === null) {
    return null
  }
  const undone = `It is undone if the index ${move.verb}s ${move.far} again, and after a fast move that can happen within minutes.`
  return `${gone === null ? 'What has gone since the peak is unknown.' : `${formatRupees(gone)} has gone since the peak.`} ${undone}`
}

export function whyNotSplit({ went, missing }: PeakSince) {
  return went === null ? `Where it went is not known: ${whyMissing(missing, 'went')}.` : null
}

function takenText({ taken_paise: taken, by_time_paise: byTime = null, by_calmer_prices_paise: calmer = null }: WorthAtTheLevel, missing: Missing) {
  if (taken === null) {
    return 'What has gone of its peak by then is unknown.'
  }
  if (byTime === null || calmer === null) {
    const why = missing[BACK_BY_TIME] === undefined ? '' : `: ${whyMissing(missing, BACK_BY_TIME)}`
    return `${formatRupees(taken)} of its peak is gone; how much of that time took is unknown${why}.`
  }
  const time = `Time took ${formatRupees(byTime)} of its peak`
  if (calmer === 0) {
    return `${time}.`
  }
  return calmer > 0 ? `${time} and calmer prices took ${formatRupees(calmer)}.` : `${time}; livelier prices gave back ${formatRupees(-calmer)}.`
}

function worthText({ highest, missing }: PeakSince, worth: WorthAtTheLevel) {
  const { by_ts: ts, paise } = worth
  const level = highest.spot_paise === null ? 'where it stood then' : `at ${strikeText(highest.spot_paise)}`
  const day = istDate(ts) === istDate(highest.ts) ? '' : ` ${onDay(ts)}`
  const back = `If the index is back ${level} at ${istTime(ts)}${day}`
  if (paise === null) {
    return `${back}, the worth of this option is unknown.`
  }
  return `${back}, this option is worth ${formatRupees(paise)}. ${takenText(worth, missing)}`
}

export function backAtTheLevel(peak: PeakSince) {
  const worth = peak.worth_at_the_peak_s_level ?? []
  return worth.map((each) => ({ key: each.by_ts, words: worthText(peak, each) }))
}

export function whyNoWorth({ missing }: PeakSince) {
  return `What it is worth with the index back at the peak's level is not known: ${whyMissing(missing, 'worth_at_the_peak_s_level')}.`
}

export interface WentPart {
  key: string
  rupees: string
  because: string
  share: number
}

function because(paise: number, { name, lost, gained }: Force) {
  if (paise === 0) {
    return `from ${name}`
  }
  return paise > 0 ? `the other way, because ${gained}` : `because ${lost}`
}

export function wentParts(peak: PeakSince): WentPart[] {
  const gone = goneSince(peak)
  if (peak.went === null || gone === null || gone === 0) {
    return []
  }
  const { went } = peak
  const lost = PARTS.reduce((sum, { key }) => sum + Math.max(0, -(went[key] ?? 0)), 0)
  return PARTS.map((force) => {
    const { key } = force
    const paise = went[key] ?? 0
    return {
      key,
      rupees: formatRupees(Math.abs(paise)),
      because: because(paise, force),
      share: lost === 0 ? 0 : Math.max(0, -paise) / lost,
    }
  })
}
