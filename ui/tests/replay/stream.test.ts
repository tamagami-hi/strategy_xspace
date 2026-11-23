import { describe, expect, it } from 'vitest'
import {
  type StreamEvent,
  applyEvents,
  holdChart,
  initialView,
  releaseChart,
  rewound,
} from '../../src/replay/stream'
import { GAP_FROM, GAP_TO, GRID, SECOND, T0, fill, point, state } from './fixtures'

const stateEvent = (data: ReturnType<typeof state>): StreamEvent => ({ kind: 'state', data })

describe('the replay reducer', () => {
  it('applies only the latest state of a batch', () => {
    const events = [1, 2, 3].map((seconds) => stateEvent(state(seconds, { spot_paise: seconds })))
    const { view } = applyEvents(initialView(GRID), events)
    expect(view.state?.ts).toBe(T0 + 3 * SECOND)
    expect(view.state?.spot_paise).toBe(3)
  })

  it('appends every chart point of every state in the batch, once and in order', () => {
    const events = [
      stateEvent(state(2, { chart_points: [point(1), point(2)] })),
      stateEvent(state(4, { chart_points: [point(3), point(4)] })),
    ]
    const { points } = applyEvents(initialView(GRID), events)
    expect(points.map((each) => each.ts)).toEqual([1, 2, 3, 4].map((seconds) => T0 + seconds * SECOND))
  })

  it('never appends a chart point twice, across batches or within one', () => {
    const first = applyEvents(initialView(GRID), [stateEvent(state(2, { chart_points: [point(1), point(2)] }))])
    const again = applyEvents(first.view, [
      stateEvent(state(3, { chart_points: [point(2), point(3)] })),
      stateEvent(state(3, { chart_points: [point(3)] })),
    ])
    expect(again.points.map((each) => each.ts)).toEqual([T0 + 3 * SECOND])
    expect(applyEvents(again.view, [stateEvent(state(3, { chart_points: [point(3)] }))]).points).toEqual([])
  })

  it('draws an absent price as absent, and a gap crossed as a break, never a zero', () => {
    const before = applyEvents(initialView(GRID), [stateEvent(state(599, { chart_points: [point(599)] }))])
    const seconds = (GAP_TO - T0) / SECOND + 1
    const { points } = applyEvents(before.view, [
      { kind: 'gap', data: { from_ts: GAP_FROM, to_ts: GAP_TO } },
      stateEvent(state(seconds, { chart_points: [point(seconds), { ts: T0 + (seconds + 1) * SECOND, price_paise: null }] })),
    ])
    expect(points).toEqual([
      { ts: GAP_FROM, value: null },
      { ts: T0 + seconds * SECOND, value: 25_000 },
      { ts: T0 + (seconds + 1) * SECOND, value: null },
    ])
  })

  it("breaks at a gap the stream names that the day's grid did not", () => {
    const later = T0 + 1000 * SECOND
    const start = applyEvents(initialView(GRID), [stateEvent(state(999, { chart_points: [point(999)] }))])
    const { view, points } = applyEvents(start.view, [
      { kind: 'gap', data: { from_ts: later, to_ts: later + 5 * SECOND } },
      stateEvent(state(1006, { chart_points: [point(1006)] })),
    ])
    expect(points[0]).toEqual({ ts: later, value: null })
    expect(view.crossed).toEqual([{ from_ts: later, to_ts: later + 5 * SECOND }])
  })

  it('keeps every fill and event coalescing passes over, and each one once', () => {
    const events: StreamEvent[] = [
      { kind: 'fill', data: fill(1) },
      { kind: 'event', data: { ts: T0, kind: 'armed', detail: 'entry armed' } },
      stateEvent(state(1)),
      { kind: 'fill', data: fill(2, { side: 'buy' }) },
      { kind: 'fill', data: fill(1) },
    ]
    const { view } = applyEvents(initialView(GRID), events)
    expect(view.fills).toEqual([fill(1), fill(2, { side: 'buy' })])
    expect(view.events).toEqual([{ ts: T0, kind: 'armed', detail: 'entry armed' }])
  })

  it('keeps the same lists when a batch brings no fill or event, so the chart keeps its marks', () => {
    const start = applyEvents(initialView(GRID), [{ kind: 'fill', data: fill(1) }])
    const { view } = applyEvents(start.view, [stateEvent(state(2))])
    expect(view.fills).toBe(start.view.fills)
  })

  it('keeps the seed only when no state has come from the stream', () => {
    const seeded = applyEvents(initialView(GRID), [{ kind: 'seed', data: state(0, { playing: false }) }])
    expect(seeded.view.state?.ts).toBe(T0)
    const moved = applyEvents(seeded.view, [stateEvent(state(5))])
    const late = applyEvents(moved.view, [{ kind: 'seed', data: state(0) }])
    expect(late.view.state?.ts).toBe(T0 + 5 * SECOND)
  })

  it('keeps the seed out of the chart: its points are only the stream\'s to give', () => {
    const { points } = applyEvents(initialView(GRID), [{ kind: 'seed', data: state(1, { chart_points: [point(1)] }) }])
    expect(points).toEqual([])
  })

  it('pauses on an error and keeps its envelope to say', () => {
    const start = applyEvents(initialView(GRID), [stateEvent(state(1))])
    const { view } = applyEvents(start.view, [
      { kind: 'error', data: { error: { code: 'market_open', message: 'the market has opened' } } },
    ])
    expect(view.state?.playing).toBe(false)
    expect(view.error?.message).toBe('the market has opened')
  })

  it('keeps saying an error while paused, and drops it once the day plays again', () => {
    const start = applyEvents(initialView(GRID), [
      { kind: 'error', data: { error: { code: 'internal', message: 'the reader failed' } } },
    ])
    const paused = applyEvents(start.view, [stateEvent(state(1, { playing: false }))])
    expect(paused.view.error?.message).toBe('the reader failed')
    expect(applyEvents(paused.view, [stateEvent(state(2))]).view.error).toBeNull()
  })

  it("does not call the stream lost when it was the server's own error event", () => {
    const { view } = applyEvents(initialView(GRID), [
      { kind: 'error', data: { error: { code: 'internal', message: 'the reader failed' } } },
      { kind: 'lost' },
    ])
    expect(view.lost).toBe(false)
  })

  it('says the stream is lost until a state comes back', () => {
    const lost = applyEvents(initialView(GRID), [{ kind: 'lost' }])
    expect(lost.view.lost).toBe(true)
    expect(applyEvents(lost.view, [stateEvent(state(1))]).view.lost).toBe(false)
  })

  it("keeps the day's summary at its end", () => {
    const summary = { trades: { value: 2, n: 2, unit: 'count' as const } }
    const { view } = applyEvents(initialView(GRID), [{ kind: 'end', data: { summary } }])
    expect(view.summary).toEqual(summary)
  })

  it("keeps the causes of the day's unknown figures beside its summary, and forgets them on a seek back", () => {
    const unknown = { causes: [], metrics: {} }
    const { view } = applyEvents(initialView(GRID), [{ kind: 'end', data: { summary: {}, unknown } }])
    expect(view.unknown).toEqual(unknown)
    expect(rewound(view, T0).unknown).toBeNull()
  })

  it('appends nothing while the chart is held, and only what follows the position after', () => {
    const start = applyEvents(initialView(GRID), [stateEvent(state(5, { chart_points: [point(5)] }))])
    const held = applyEvents(holdChart(start.view), [stateEvent(state(6, { chart_points: [point(6)] }))])
    expect(held.points).toEqual([])
    expect(held.view.state?.ts).toBe(T0 + 6 * SECOND)
    const released = releaseChart(held.view, T0 + 100 * SECOND)
    const { points } = applyEvents(released, [stateEvent(state(101, { chart_points: [point(100), point(101)] }))])
    expect(points.map((each) => each.ts)).toEqual([T0 + 101 * SECOND])
  })

  it('forgets what lies after a seek back, and the end it had reached', () => {
    const start = applyEvents(initialView(GRID), [
      { kind: 'fill', data: fill(5) },
      { kind: 'fill', data: fill(50) },
      { kind: 'event', data: { ts: T0 + 50 * SECOND, kind: 'stop', detail: 'stop hit' } },
      { kind: 'gap', data: { from_ts: T0 + 60 * SECOND, to_ts: T0 + 61 * SECOND } },
      { kind: 'end', data: { summary: {} } },
    ])
    const view = rewound(start.view, T0 + 10 * SECOND)
    expect(view.fills).toEqual([fill(5)])
    expect(view.events).toEqual([])
    expect(view.crossed).toEqual([])
    expect(view.summary).toBeNull()
  })
})
