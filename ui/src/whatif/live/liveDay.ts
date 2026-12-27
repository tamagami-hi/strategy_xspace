import { istTime } from '../../format/time'
import type { ReplaySession } from '../../replay/useReplaySession'
import type { LiveSnapshot, LiveStateName, LiveStatus, LiveUnderlying } from '../../api/types/live'

const MAY_RUN: readonly LiveStateName[] = ['waiting', 'live', 'stopped']
const HAS_TODAY: readonly LiveStateName[] = ['live', 'stopped']

export function isRunning({ state }: Pick<LiveStatus, 'state'>) {
  return MAY_RUN.includes(state)
}

export function rowOf(status: LiveStatus | undefined, underlying: string): LiveUnderlying | null {
  return status?.underlyings.find((each) => each.underlying === underlying) ?? null
}

export function snapshotOf(status: LiveStatus | undefined, underlying: string): LiveSnapshot | null {
  return status?.snapshots.find((each) => each.underlying === underlying) ?? null
}

export function chosenIndex(status: LiveStatus | undefined, asked: string | null): string {
  const kept = status?.underlyings.filter((each) => each.refused === null).map((each) => each.underlying) ?? []
  const shown = status?.snapshots.map((each) => each.underlying) ?? []
  const names = [...kept, ...shown]
  return asked !== null && (names.length === 0 || names.includes(asked)) ? asked : (names.at(0) ?? '')
}

export function dayToOpen(status: LiveStatus | undefined, underlying: string): string | null {
  if (status === undefined) {
    return null
  }
  if (!HAS_TODAY.includes(status.state)) {
    return snapshotOf(status, underlying)?.date ?? null
  }
  const row = rowOf(status, underlying)
  return row !== null && row.refused === null && row.minutes > 0 ? status.date : null
}

export function waitsUntil(status: LiveStatus | undefined, first: string | undefined): string | null {
  const isToday = status !== undefined && isRunning(status)
  return isToday && first !== undefined && istTime(status.now_ts) < first ? first : null
}

export function liveNote({ live, date }: Pick<ReplaySession, 'live' | 'date'>): string | null {
  if (live === undefined) {
    return null
  }
  return live.snapshot ? `Snapshot of ${date}` : 'Live'
}
