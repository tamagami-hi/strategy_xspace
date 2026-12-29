import type { ReplayEnd, ReplayError, ReplayEvent, ReplayFill, ReplayGapEvent, ReplayLevels, ReplayState } from '../api/types/replay'
import type { ErrorEnvelope } from '../api/types'
import { EMPTY_BOOK, type LevelBook, addLevels, cutBook } from './levelBook'
import { EVENT_ROWS, FILL_ROWS, GAP_ROWS, addedInOrder, replacedInOrder } from './rows'

export const LOST_GRACE_MS = 5_000

export interface ReplayHistory {
  missed: number
  fills: ReplayFill[]
  events: ReplayEvent[]
  gaps: ReplayGapEvent[]
}

export type StreamEvent =
  | { kind: 'state' | 'seed'; data: ReplayState }
  | { kind: 'fill'; data: ReplayFill }
  | { kind: 'event'; data: ReplayEvent }
  | { kind: 'gap'; data: ReplayGapEvent }
  | { kind: 'levels'; data: ReplayLevels }
  | { kind: 'history'; data: ReplayHistory }
  | { kind: 'end'; data: ReplayEnd }
  | { kind: 'error'; data: ErrorEnvelope }
  | { kind: 'lost' }

export interface ReplayView {
  state: ReplayState | null
  fills: ReplayFill[]
  events: ReplayEvent[]
  crossed: ReplayGapEvent[]
  levels: LevelBook
  end: ReplayEnd | null
  error: ReplayError | null
  lost: boolean
}

export function initialView(): ReplayView {
  return { state: null, fills: [], events: [], crossed: [], levels: EMPTY_BOOK, end: null, error: null, lost: false }
}

function step(view: ReplayView, event: StreamEvent): ReplayView {
  switch (event.kind) {
    case 'state':
      return {
        ...view,
        state: event.data,
        lost: false,
        error: event.data.playing ? null : view.error,
        end: view.state !== null && event.data.ts < view.state.ts ? null : view.end,
      }
    case 'seed':
      return view.state === null ? { ...view, state: event.data } : view
    case 'fill':
      return { ...view, fills: addedInOrder(view.fills, event.data, FILL_ROWS) }
    case 'event':
      return { ...view, events: addedInOrder(view.events, event.data, EVENT_ROWS) }
    case 'gap':
      return { ...view, crossed: addedInOrder(view.crossed, event.data, GAP_ROWS) }
    case 'levels':
      return { ...view, levels: addLevels(view.levels, event.data) }
    case 'history':
      return {
        ...view,
        fills: replacedInOrder(view.fills, event.data.fills, FILL_ROWS),
        events: replacedInOrder(view.events, event.data.events, EVENT_ROWS),
        crossed: replacedInOrder(view.crossed, event.data.gaps, GAP_ROWS),
        end: null,
      }
    case 'end':
      return { ...view, end: event.data.summary ? event.data : null }
    case 'error':
      return { ...view, error: event.data.error, state: view.state && { ...view.state, playing: false } }
    case 'lost':
      return { ...view, lost: true }
  }
}

export function applyEvents(view: ReplayView, events: StreamEvent[]): ReplayView {
  const refused = events.some((event) => event.kind === 'error')
  const kept = refused ? events.filter((event) => event.kind !== 'lost') : events
  return kept.reduce(step, view)
}

function until<Row>(rows: Row[], ts: number, at: (row: Row) => number) {
  return rows.some((row) => at(row) > ts) ? rows.filter((row) => at(row) <= ts) : rows
}

export function reached(view: ReplayView, ts: number): Pick<ReplayView, 'fills' | 'events' | 'crossed' | 'levels'> {
  if (view.end !== null) {
    return view
  }
  return {
    fills: until(view.fills, ts, (fill) => fill.ts),
    events: until(view.events, ts, (event) => event.ts),
    crossed: until(view.crossed, ts, (gap) => gap.from_ts),
    levels: cutBook(view.levels, ts),
  }
}

export function rewound(view: ReplayView, ts: number): ReplayView {
  if (view.end !== null && view.state?.ts === ts) {
    return view
  }
  return {
    ...view,
    ...reached({ ...view, end: null }, ts),
    end: null,
  }
}
