import type { PeakSince, WhatIfReason, WhatIfSetting } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { strikeText } from '../format/strike'
import { istTime } from '../format/time'
import { known } from '../format/unknown'
import { reasonWords } from './reasonWords'
import { pointsText } from './timeWords'
import { strikeOf } from './useContract'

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

function reasonsOf({ missing }: PeakSince) {
  return Object.values(missing)
}

export function whyWithheld(peak: PeakSince): string | null {
  const moves = peak.way === 'fall' ? 'falls' : 'rises'
  if (reasonsOf(peak).includes('peak_failed')) {
    return `What it takes to see the peak again is not shown: after fast ${moves} the real premiums did not follow the rule.`
  }
  return reasonsOf(peak).includes('peak_not_judged_yet')
    ? `What it takes to see the peak again is not shown yet: it has not been held against real premiums after fast ${moves}.`
    : null
}

function isOutOfReach(peak: PeakSince) {
  return peak.level_to_see_it_again_paise === null && reasonsOf(peak).includes('out_of_reach')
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
  const reason: WhatIfReason | undefined = reasonsOf(peak).find((each) => each !== undefined)
  return `The level it takes now is not known: ${reasonWords(reason)}.`
}

export function peakText(peak: PeakSince) {
  const { way, highest } = peak
  const then = known(highest.spot_paise, strikeText)
  return `Its highest price since the ${way} began: ${known(highest.paise, formatRupees)} at ${istTime(highest.ts)}, with the index at ${then}. ${takesNow(peak)}`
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
