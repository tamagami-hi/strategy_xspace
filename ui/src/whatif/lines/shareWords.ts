import type { WhatIfPaise } from '../../api/types/whatif'
import type { AfterTheHour, ShareAnswer, ShareHour, ShareMover, ShareRefusedReason } from '../../api/types/whatifShare'
import { countText, counted } from '../../format/counts'
import { istTime } from '../../format/time'
import type { ShareMove } from '../useShareHour'
import { levelText } from './figureText'
import { dayText } from './words'

const BANKS = 'banks'
const HUNDREDTHS = 100
const REFUSED: Record<ShareRefusedReason, string> = {
  not_tested: 'At this minute the answer has not passed its test, so nothing is asked.',
  too_late: 'After 14:15 no whole hour that was tested is left, so nothing is asked.',
  no_weight: 'No list of weights younger than 240 days names it.',
  no_prices: 'Its prices of the days before are not all there.',
  too_few_hours: 'Too few past hours hold a move of it to learn from.',
  no_vix: 'India VIX is not known at this minute.',
  beyond_tested: 'That is further than any move that was tested.',
}
export const NO_OPTIONS = 'What options would cost then has not been tested, so it is not shown.'

export function shareRefusedWords(reason: ShareRefusedReason) {
  return REFUSED[reason] ?? reason
}

export function plainPercent(percent: number) {
  return `${Math.round(Math.abs(percent) * HUNDREDTHS) / HUNDREDTHS}%`
}

export function moverName({ of, weight_percent: weight }: Pick<ShareMover, 'of' | 'weight_percent'>) {
  const name = of === BANKS ? 'The banks' : of
  return weight === null ? name : `${name}, ${plainPercent(weight)} of the index`
}

export function moveIf({ of, percent }: ShareMove) {
  const isMany = of === BANKS
  const goes = percent < 0 ? (isMany ? 'fall' : 'falls') : isMany ? 'rise' : 'rises'
  return `If ${isMany ? 'the banks' : of} ${goes} ${plainPercent(percent)}`
}

function between({ p5, p95 }: AfterTheHour<WhatIfPaise>) {
  return `between ${levelText(p5)} and ${levelText(p95)}`
}

function last(levels: NonNullable<ShareHour['levels']>): AfterTheHour<WhatIfPaise> {
  const end = (line: readonly WhatIfPaise[]) => line.at(-1) ?? null
  return { p5: end(levels.p5), p25: end(levels.p25), p50: end(levels.p50), p75: end(levels.p75), p95: end(levels.p95) }
}

export function hourWords({ ends_ts: ends }: ShareAnswer, hour: ShareHour, underlying: string): readonly string[] {
  const { of, percent, levels, without, alone_percent: alone, paths, of_paths: every } = hour
  if (levels === null || without === null) {
    return []
  }
  const [isMany, isFall] = [of === BANKS, percent < 0]
  const [name, after] = [isMany ? 'the banks' : of, last(levels)]
  const own = alone === null ? '' : ` ${isMany ? 'Their' : 'Its'} own weight alone moves ${underlying} by ${plainPercent(alone)}.`
  const went = `${isMany ? 'the banks' : of} ${isFall ? 'fell' : 'rose'} like this`
  const rests = paths === null ? '' : ` It rests on ${countText(paths)} of ${countText(every)} paths.`
  return [
    `${moveIf(hour)} by ${istTime(ends)}, ${underlying} stands ${between(after)} in 90 of 100 paths, with ${levelText(after.p50)} in the middle. Without it, ${between(without)}.${own}`,
    `This tells what came along in past hours in which ${went}. It does not foretell that ${name} will ${isFall ? 'fall' : 'rise'}.${rests}`,
  ]
}

export function pricesEnd({ prices_until: until, days_without_prices: missing }: ShareMover) {
  return until === null || missing === null || missing === 0 ? null : `Its prices end on ${dayText(until)}: ${counted(missing, 'trading days')} since are missing.`
}
