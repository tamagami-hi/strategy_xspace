import type { LiveStatus } from '../../api/types/live'
import { istTime } from '../../format/time'
import { isRunning } from './liveDay'
import { standWords } from './liveWords'

export function whyShut(status: LiveStatus, now: number): string | null {
  const { opens_ts: opens, closes_ts: closes } = status
  if (!isRunning(status) || opens === null || closes === null) {
    return standWords(status)
  }
  if (now < opens) {
    return `Live data opens at ${istTime(opens)}.`
  }
  return now < closes ? null : standWords({ ...status, state: 'closed' })
}

export function nextTurn({ opens_ts: opens, closes_ts: closes }: Pick<LiveStatus, 'opens_ts' | 'closes_ts'>, now: number): number | null {
  return [opens, closes].find((each) => each !== null && each > now) ?? null
}
