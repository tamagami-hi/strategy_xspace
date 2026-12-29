import { vixText } from '../format/numbers'
import { istTime } from '../format/time'
import { originOf } from '../replay/charts/candles'
import type { ReplaySession } from '../replay/useReplaySession'
import { MINUTE_MS } from './events/kinds'

const VIX_COUNTS_AFTER_MS = 15 * MINUTE_MS
const MINUTES_TELL_AFTER_MS = 30 * MINUTE_MS

export function openingOf({ grid }: Pick<ReplaySession, 'grid'>) {
  return originOf(grid.first_ts)
}

export function isEveningVix(minute: number, opens: number) {
  return minute < opens + VIX_COUNTS_AFTER_MS
}

export function eveningVixText(vix: number) {
  return `India VIX closed at ${vixText(vix)} the evening before.`
}

export function whyEveningVix(opens: number) {
  return `It counts until ${istTime(opens + VIX_COUNTS_AFTER_MS)}, because the first minutes of a day move it too much.`
}

export function fewMinutesText(minute: number, opens: number) {
  const from = opens + MINUTES_TELL_AFTER_MS
  return minute < from
    ? `How lively today is rests on few minutes so far. Until ${istTime(from)} one quiet minute narrows the cloud more than it does later in the day, and one lively minute widens it more.`
    : null
}
