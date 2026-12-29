import { describe, expect, it } from 'vitest'
import type { ReplayEnd, ReplaySummary } from '../../src/api/types/replay'
import { EMPTY_BOOK } from '../../src/replay/levelBook'
import { type StreamEvent, applyEvents, initialView, reached, rewound } from '../../src/replay/stream'
import { GAP_FROM, GAP_TO, T0, at, event, fill, state } from './fixtures'

const stateEvent = (data: ReturnType<typeof state>): StreamEvent => ({ kind: 'state', data })

describe('the history a connection is sent', () => {
  const gap = { from_ts: GAP_FROM, to_ts: GAP_TO }

  it("takes the history's fills, events and gaps in place of its own, in time order", () => {
    const start = applyEvents(initialView(), [{ kind: 'fill', data: fill(1) }, { kind: 'event', data: event(0) }])
    const history: StreamEvent = {
      kind: 'history',
      data: { missed: 300, fills: [fill(4, { side: 'buy' }), fill(1)], events: [event(3)], gaps: [gap] },
    }
    const view = applyEvents(start, [history, history])
    expect(view.fills).toEqual([fill(1), fill(4, { side: 'buy' })])
    expect(view.events).toEqual([event(3)])
    expect(view.crossed).toEqual([gap])
  })

  it('holds no fill past a seek back it missed, once the history comes', () => {
    const start = applyEvents(initialView(), [1, 5, 9].map((seconds): StreamEvent => ({ kind: 'fill', data: fill(seconds) })))
    const view = applyEvents(start, [{ kind: 'history', data: { missed: 40, fills: [fill(1)], events: [], gaps: [] } }])
    expect(view.fills).toEqual([fill(1)])
  })

  it('keeps the same lists when it brings what the view holds, so the chart keeps its marks', () => {
    const start = applyEvents(initialView(), [{ kind: 'fill', data: fill(1) }])
    const view = applyEvents(start, [{ kind: 'history', data: { missed: 0, fills: [fill(1)], events: [], gaps: [] } }])
    expect(view.fills).toBe(start.fills)
    expect(view.events).toBe(start.events)
    expect(view.crossed).toBe(start.crossed)
  })

  it("forgets a finished day's end at a history, and keeps the end sent after it", () => {
    const ended = applyEvents(initialView(), [{ kind: 'fill', data: fill(9) }, { kind: 'end', data: { summary: {} } }])
    const history: StreamEvent = { kind: 'history', data: { missed: 40, fills: [fill(1)], events: [], gaps: [] } }
    expect(applyEvents(ended, [history]).end).toBeNull()
    expect(applyEvents(ended, [history, { kind: 'end', data: { summary: {} } }]).end).toEqual({ summary: {} })
  })

  it('puts a fill that comes out of order in its place, and one it holds only once', () => {
    const view = applyEvents(initialView(), [5, 3, 5, 7].map((seconds): StreamEvent => ({ kind: 'fill', data: fill(seconds) })))
    expect(view.fills).toEqual([fill(3), fill(5), fill(7)])
  })
})

describe('the replay reducer', () => {
  it('applies only the latest state of a batch', () => {
    const events = [1, 2, 3].map((seconds) => stateEvent(state(seconds, { spot_paise: seconds })))
    const view = applyEvents(initialView(), events)
    expect(view.state?.ts).toBe(at(3))
    expect(view.state?.spot_paise).toBe(3)
  })

  it('keeps every fill and event coalescing passes over, and each one once', () => {
    const events: StreamEvent[] = [
      { kind: 'fill', data: fill(1) },
      { kind: 'event', data: event(0) },
      stateEvent(state(1)),
      { kind: 'fill', data: fill(2, { side: 'buy' }) },
      { kind: 'fill', data: fill(1) },
      { kind: 'event', data: event(0) },
    ]
    const view = applyEvents(initialView(), events)
    expect(view.fills).toEqual([fill(1), fill(2, { side: 'buy' })])
    expect(view.events).toEqual([event(0)])
  })

  it('keeps two events of one kind and second apart when their leg differs', () => {
    const view = applyEvents(initialView(), [
      { kind: 'event', data: event(0, { leg: 0 }) },
      { kind: 'event', data: event(0, { leg: 1 }) },
    ])
    expect(view.events).toHaveLength(2)
  })

  it('keeps each gap crossed once', () => {
    const gap: StreamEvent = { kind: 'gap', data: { from_ts: GAP_FROM, to_ts: GAP_TO } }
    expect(applyEvents(initialView(), [gap, gap]).crossed).toEqual([{ from_ts: GAP_FROM, to_ts: GAP_TO }])
  })

  it('keeps the same lists when a batch brings no fill or event, so the chart keeps its marks', () => {
    const start = applyEvents(initialView(), [{ kind: 'fill', data: fill(1) }])
    const view = applyEvents(start, [stateEvent(state(2))])
    expect(view.fills).toBe(start.fills)
    expect(view.events).toBe(start.events)
  })

  it('keeps the seed only when no state has come from the stream', () => {
    const seeded = applyEvents(initialView(), [{ kind: 'seed', data: state(0, { playing: false }) }])
    expect(seeded.state?.ts).toBe(T0)
    const moved = applyEvents(seeded, [stateEvent(state(5))])
    const late = applyEvents(moved, [{ kind: 'seed', data: state(0) }])
    expect(late.state?.ts).toBe(at(5))
  })

  it('pauses on an error and keeps its envelope to say', () => {
    const start = applyEvents(initialView(), [stateEvent(state(1))])
    const view = applyEvents(start, [
      { kind: 'error', data: { error: { code: 'market_open', message: 'the market has opened' } } },
    ])
    expect(view.state?.playing).toBe(false)
    expect(view.error?.message).toBe('the market has opened')
  })

  it('keeps saying an error while paused, and drops it once the day plays again', () => {
    const start = applyEvents(initialView(), [
      { kind: 'error', data: { error: { code: 'internal', message: 'the reader failed' } } },
    ])
    const paused = applyEvents(start, [stateEvent(state(1, { playing: false }))])
    expect(paused.error?.message).toBe('the reader failed')
    expect(applyEvents(paused, [stateEvent(state(2))]).error).toBeNull()
  })

  it("does not call the stream lost when it was the server's own error event", () => {
    const view = applyEvents(initialView(), [
      { kind: 'error', data: { error: { code: 'internal', message: 'the reader failed' } } },
      { kind: 'lost' },
    ])
    expect(view.lost).toBe(false)
  })

  it('says the stream is lost until a state comes back', () => {
    const lost = applyEvents(initialView(), [{ kind: 'lost' }])
    expect(lost.lost).toBe(true)
    expect(applyEvents(lost, [stateEvent(state(1))]).lost).toBe(false)
  })

  it("keeps the day's whole end: its summary, the day as traded and the filters that leave it out", () => {
    const end = {
      summary: { trades: { value: 0, n: 0, unit: 'count' as const } },
      traded: { net_pnl_paise: 312_345, gross_pnl_paise: 330_400, charges_paise: 18_055, trades: 4 },
      left_out_by: [{ filter: 'dte' as const, day: 6, setting: [0, 1] }],
    }
    expect(applyEvents(initialView(), [{ kind: 'end', data: end }]).end).toEqual(end)
  })

  it('keeps no end when the day ends with no strategy attached', () => {
    const bare = JSON.parse('{"summary":null}') as ReplayEnd
    expect(applyEvents(initialView(), [{ kind: 'end', data: bare }]).end).toBeNull()
  })

  it("keeps the causes of the day's unknown figures beside its summary, and forgets them on a seek back", () => {
    const unknown = { causes: [], metrics: {} }
    const view = applyEvents(initialView(), [{ kind: 'end', data: { summary: {}, unknown } }])
    expect(view.end?.unknown).toEqual(unknown)
    expect(rewound(view, T0).end).toBeNull()
  })

  it('shows nothing after the second shown, keeping the same lists while there is nothing to hide', () => {
    const view = { ...initialView(), fills: [fill(1), fill(9)], events: [event(2), event(8)], crossed: [{ from_ts: at(7), to_ts: at(8) }] }
    expect(reached(view, at(7) - 1)).toEqual({ fills: [fill(1)], events: [event(2)], crossed: [], levels: EMPTY_BOOK })
    const all = reached(view, at(9))
    expect(all.fills).toBe(view.fills)
    expect(all.events).toBe(view.events)
    expect(all.crossed).toBe(view.crossed)
  })

  it('shows everything once the day has ended, a fill of the settlement after the last second too', () => {
    const view = { ...initialView(), fills: [fill(99)], end: { summary: {} as ReplaySummary } }
    expect(reached(view, at(9)).fills).toEqual([fill(99)])
  })

  it('forgets what lies after a seek back, and the end it had reached', () => {
    const start = applyEvents(initialView(), [
      { kind: 'fill', data: fill(5) },
      { kind: 'fill', data: fill(50) },
      { kind: 'event', data: event(10) },
      { kind: 'event', data: event(50) },
      { kind: 'gap', data: { from_ts: at(60), to_ts: at(61) } },
      { kind: 'end', data: { summary: {} } },
    ])
    const view = rewound(start, at(10))
    expect(view.fills).toEqual([fill(5)])
    expect(view.events).toEqual([event(10)])
    expect(view.crossed).toEqual([])
    expect(view.end).toBeNull()
  })

  it('keeps the end that came before the answer to the seek that reached it, and the settlement after the last second', () => {
    const end = { summary: {} as ReplaySummary }
    const view = applyEvents(initialView(), [
      stateEvent(state(5)),
      stateEvent(state(9)),
      { kind: 'fill', data: fill(99) },
      { kind: 'end', data: end },
    ])
    expect(rewound(view, at(9)).end).toEqual(end)
    expect(rewound(view, at(9)).fills).toEqual([fill(99)])
  })

  it('takes the end away at the first state of an earlier second, before the seek back is answered', () => {
    const ended = applyEvents(initialView(), [stateEvent(state(9)), { kind: 'fill', data: fill(8) }, { kind: 'end', data: { summary: {} } }])
    expect(applyEvents(ended, [stateEvent(state(9))]).end).not.toBeNull()
    const back = applyEvents(ended, [stateEvent(state(5))])
    expect(back.end).toBeNull()
    expect(rewound(back, at(5)).end).toBeNull()
    expect(rewound(back, at(5)).fills).toEqual([])
  })

  it('keeps the levels each event brings and shows none past the second shown', () => {
    const levels: StreamEvent = {
      kind: 'levels',
      data: {
        from_start: true,
        defs: [],
        from_ts: at(1),
        after: [4, 5],
        lines: { 'book:mtm': [1, 5, 10] },
        steps: [{ ts: at(5), key: 'leg:0:stop', value: 13_140 }],
        marks: [{ ts: at(10), kind: 'exit', index: 0 }],
      },
    }
    const view = applyEvents(initialView(), [levels])
    expect(view.levels.seconds).toEqual([at(1), at(5), at(10)])
    const shown = reached(view, at(5)).levels
    expect(shown.seconds).toEqual([at(1), at(5)])
    expect(shown.lines['book:mtm']).toEqual([1, 5])
    expect(shown.marks).toEqual([])
    expect(reached(view, at(10)).levels).toBe(view.levels)
    const back = rewound(view, at(4))
    expect(back.levels.seconds).toEqual([at(1)])
    expect(back.levels.steps).toEqual([])
  })
})
