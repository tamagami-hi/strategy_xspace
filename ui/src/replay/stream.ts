import type {
  ChartPoint,
  Gap,
  ReplayEnd,
  ReplayError,
  ReplayEvent,
  ReplayFill,
  ReplayGapEvent,
  ReplayGrid,
  ReplayState,
  ReplaySummary,
} from '../api/types/replay'
import type { ErrorEnvelope } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import type { LinePoint } from '../charts/PriceChart'
import { linePoint, withBreaks } from './chartData'

export type StreamEvent =
  | { kind: 'state' | 'seed'; data: ReplayState }
  | { kind: 'fill'; data: ReplayFill }
  | { kind: 'event'; data: ReplayEvent }
  | { kind: 'gap'; data: ReplayGapEvent }
  | { kind: 'end'; data: ReplayEnd }
  | { kind: 'error'; data: ErrorEnvelope }
  | { kind: 'lost' }

export interface ReplayView {
  state: ReplayState | null
  fills: ReplayFill[]
  events: ReplayEvent[]
  crossed: ReplayGapEvent[]
  gaps: Gap[]
  summary: ReplaySummary | null
  unknown: Unknowns | null
  error: ReplayError | null
  lost: boolean
  lastPointTs: number
  chartHeld: boolean
}

export interface Frame {
  view: ReplayView
  points: LinePoint[]
}

export function initialView(grid: ReplayGrid): ReplayView {
  return {
    state: null,
    fills: [],
    events: [],
    crossed: [],
    gaps: grid.gaps,
    summary: null,
    unknown: null,
    error: null,
    lost: false,
    lastPointTs: Number.NEGATIVE_INFINITY,
    chartHeld: false,
  }
}

function addOnce<Row>(rows: Row[], row: Row) {
  const text = JSON.stringify(row)
  return rows.some((each) => JSON.stringify(each) === text) ? rows : [...rows, row]
}

function crossedGap(view: ReplayView, gap: ReplayGapEvent) {
  const crossed = addOnce(view.crossed, gap)
  const gaps: Gap[] = crossed === view.crossed ? view.gaps : [...view.gaps, [gap.from_ts, gap.to_ts]]
  return { ...view, crossed, gaps }
}

function step(view: ReplayView, event: StreamEvent): ReplayView {
  switch (event.kind) {
    case 'state':
      return { ...view, state: event.data, lost: false, error: event.data.playing ? null : view.error }
    case 'seed':
      return view.state === null ? { ...view, state: event.data } : view
    case 'fill':
      return { ...view, fills: addOnce(view.fills, event.data) }
    case 'event':
      return { ...view, events: addOnce(view.events, event.data) }
    case 'gap':
      return crossedGap(view, event.data)
    case 'end':
      return { ...view, summary: event.data.summary, unknown: event.data.unknown ?? null }
    case 'error':
      return { ...view, error: event.data.error, state: view.state && { ...view.state, playing: false } }
    case 'lost':
      return { ...view, lost: true }
  }
}

function pointsOf(event: StreamEvent): ChartPoint[] {
  return event.kind === 'state' ? event.data.chart_points : []
}

function freshPoints(view: ReplayView, events: StreamEvent[]) {
  let last = view.lastPointTs
  return events.flatMap(pointsOf).filter((point) => {
    const fresh = point.ts > last
    last = fresh ? point.ts : last
    return fresh
  })
}

export function applyEvents(view: ReplayView, events: StreamEvent[]): Frame {
  const refused = events.some((event) => event.kind === 'error')
  const kept = refused ? events.filter((event) => event.kind !== 'lost') : events
  const next = kept.reduce(step, view)
  const fresh = next.chartHeld ? [] : freshPoints(next, kept)
  const line = fresh.map((point) => linePoint(point.ts, point.price_paise))
  return {
    view: { ...next, lastPointTs: fresh.at(-1)?.ts ?? next.lastPointTs },
    points: withBreaks(line, next.gaps, next.lastPointTs),
  }
}

export function holdChart(view: ReplayView): ReplayView {
  return { ...view, chartHeld: true }
}

export function releaseChart(view: ReplayView, ts: number): ReplayView {
  return { ...view, chartHeld: false, lastPointTs: ts }
}

export function rewound(view: ReplayView, ts: number): ReplayView {
  return {
    ...view,
    fills: view.fills.filter((fill) => fill.ts <= ts),
    events: view.events.filter((event) => event.ts <= ts),
    crossed: view.crossed.filter((gap) => gap.from_ts <= ts),
    summary: null,
    unknown: null,
  }
}
