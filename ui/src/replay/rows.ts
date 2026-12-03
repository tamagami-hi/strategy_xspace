import type { ReplayEvent, ReplayFill, ReplayGapEvent } from '../api/types/replay'

export interface RowKind<Row> {
  at: (row: Row) => number
  key: (row: Row) => string
}

export const FILL_ROWS: RowKind<ReplayFill> = {
  at: (fill) => fill.ts,
  key: (fill) => [fill.ts, fill.leg, fill.security_id, fill.side, fill.qty, fill.price_paise, fill.reason].join('|'),
}

export const EVENT_ROWS: RowKind<ReplayEvent> = {
  at: (event) => event.ts,
  key: (event) => [event.ts, event.kind, event.leg, event.security_id, event.detail].join('|'),
}

export const GAP_ROWS: RowKind<ReplayGapEvent> = {
  at: (gap) => gap.from_ts,
  key: (gap) => [gap.from_ts, gap.to_ts].join('|'),
}

export function addedInOrder<Row>(rows: Row[], row: Row, { at, key }: RowKind<Row>): Row[] {
  const ts = at(row)
  let place = rows.length
  while (place > 0 && at(rows[place - 1]) > ts) {
    place -= 1
  }
  const id = key(row)
  for (let look = place - 1; look >= 0 && at(rows[look]) === ts; look -= 1) {
    if (key(rows[look]) === id) {
      return rows
    }
  }
  return [...rows.slice(0, place), row, ...rows.slice(place)]
}

export function replacedInOrder<Row>(held: Row[], given: readonly Row[], { at, key }: RowKind<Row>): Row[] {
  const ordered = given.toSorted((left, right) => at(left) - at(right))
  const same = ordered.length === held.length && ordered.every((row, index) => key(row) === key(held[index]))
  return same ? held : ordered
}
