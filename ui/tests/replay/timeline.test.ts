import { describe, expect, it } from 'vitest'
import type { ClosedTrade, ReplayEvent, ReplayFill, ReplayGapEvent } from '../../src/api/types/replay'
import { byMinute, happenings } from '../../src/replay/timeline'
import { CE, PE, at, event, fill, instrumentsOf, trade } from './fixtures'

interface Given {
  fills?: ReplayFill[]
  events?: ReplayEvent[]
  gaps?: ReplayGapEvent[]
  closed?: ClosedTrade[]
}

function told({ fills = [], events = [], gaps = [], closed = [] }: Given) {
  return happenings(fills, events, gaps, closed, instrumentsOf(CE, PE))
}

function one(given: Given) {
  const [row] = told(given)
  return row
}

describe('what happened', () => {
  it('puts the newest first, so what just happened shows without scrolling', () => {
    const rows = told({ fills: [fill(1)], events: [event(3)], gaps: [{ from_ts: at(2), to_ts: at(2) }] })
    expect(rows.map((row) => row.ts)).toEqual([at(3), at(2), at(1)])
    expect(rows.map((row) => row.kind)).toEqual(['strategy', 'data', 'trade'])
  })

  it('gives each thing that happened at one second a key of its own', () => {
    const rows = told({
      fills: [fill(1), fill(1, { leg: 1, key: PE.key }), fill(1, { side: 'buy' })],
      events: [event(1), event(1)],
    })
    expect(new Set(rows.map((row) => row.key)).size).toBe(5)
  })

  it.each([
    ['sell', 'entry', 'Sold 65 NIFTY 25,000 CE at ₹101.70', 'Leg 1, entry'],
    ['buy', 'entry', 'Bought 65 NIFTY 25,000 CE at ₹101.70', 'Leg 1, entry'],
    ['buy', 'stop_loss', 'Bought back 65 NIFTY 25,000 CE at ₹101.70', 'Leg 1, stop loss'],
    ['sell', 'target', 'Sold out 65 NIFTY 25,000 CE at ₹101.70', 'Leg 1, target'],
    ['sell', 're_entry', 'Sold 65 NIFTY 25,000 CE at ₹101.70', 'Leg 1, re-entry'],
    ['buy', 'time_exit', 'Bought back 65 NIFTY 25,000 CE at ₹101.70', 'Leg 1, exit time'],
  ] as const)('says a %s for %s as what it did, its leg counted from 1', (side, reason, title, detail) => {
    expect(one({ fills: [fill(1, { side, reason })] })).toMatchObject({ title, detail, kind: 'trade', mood: side })
  })

  it("gives an exit its trade's P&L, and an entry none", () => {
    const closed = [
      trade({ leg: 1, exit_ts: at(9), pnl_paise: 1 }),
      trade({ key: PE.key, exit_ts: at(9), pnl_paise: 2 }),
      trade({ entry_ts: at(1), exit_ts: at(9), pnl_paise: -118_950 }),
    ]
    const [exit, entry] = told({ fills: [fill(1), fill(9, { side: 'buy', reason: 'stop_loss' })], closed })
    expect(exit.pnl).toBe(-118_950)
    expect(entry.pnl).toBeUndefined()
  })

  it('keeps an unknown P&L unknown, and names none for an exit whose trade it was not told of', () => {
    const exit = fill(9, { side: 'buy', reason: 'stop_loss' })
    expect(one({ fills: [exit], closed: [trade({ exit_ts: at(9), pnl_paise: null })] }).pnl).toBeNull()
    expect(one({ fills: [exit], closed: [trade({ exit_ts: at(8) })] }).pnl).toBeUndefined()
    expect(one({ fills: [exit] }).pnl).toBeUndefined()
  })

  it('says an event in words, with its leg, its instrument and its detail', () => {
    const row = one({ events: [event(5, { kind: 'trail_to_breakeven', leg: 1, key: PE.key, detail: '{"from":10170,"reason":"stop_loss"}' })] })
    expect(row).toMatchObject({
      title: 'The stop moved to the entry price',
      detail: 'Leg 2, NIFTY 25,000 PE, from 10170; reason stop loss',
      kind: 'strategy',
      mood: 'plain',
    })
  })

  it.each([
    ['re_entry_armed', 'Re-entry armed', 'plain'],
    ['cross_fired', 'A crossing fired', 'plain'],
    ['adjustment', 'A stop or target opened a lazy leg', 'plain'],
    ['skip_day', 'The strategy stays out today', 'alert'],
    ['unresolved_leg', 'A leg could not be chosen', 'alert'],
    ['under_min_premium', 'A leg is priced under its minimum premium: it waits', 'plain'],
    ['floor_wait_ended', "A leg's wait for its minimum premium ended unopened", 'plain'],
    ['level_unknown', 'A stop or target level is not known', 'alert'],
    ['entry_missed', 'Entry missed', 'alert'],
    ['square_off', 'Squared off', 'plain'],
    ['overall_risk_suspended', 'A leg has no price: the overall stops wait', 'alert'],
    ['overall_risk_resumed', 'The overall stops judge again', 'plain'],
    ['exit_awaits_price', 'A level on the underlying was reached where the leg had no price: it closes at its next price', 'alert'],
    ['chain_unread', 'The option chain is not read: rules on it wait', 'plain'],
    ['spot_unknown', "The underlying's own price is not known: rules on it wait", 'plain'],
    ['volume_unknown', 'The traded volume is not known: rules on it wait', 'plain'],
    ['a_kind_to_come', 'a kind to come', 'plain'],
  ])('says %s as "%s"', (kind, title, mood) => {
    expect(one({ events: [event(5, { kind })] })).toMatchObject({ title, mood })
  })

  it('keeps an order apart from what the strategy decided', () => {
    expect(one({ events: [event(5, { kind: 'order', detail: '{"state":"pending"}' })] })).toMatchObject({ kind: 'order', title: 'Order', detail: 'state pending' })
  })

  it('keeps a detail that is no JSON as it was written', () => {
    expect(one({ events: [event(5, { detail: 'entry armed' })] }).detail).toBe('entry armed')
  })

  it('says a gap as data not captured, until when', () => {
    expect(one({ gaps: [{ from_ts: at(7), to_ts: at(9) }] })).toMatchObject({
      ts: at(7),
      kind: 'data',
      mood: 'alert',
      title: 'No data captured',
      detail: 'until 09:15:09',
    })
  })
})

describe('byMinute', () => {
  it('parts the rows by their minute, newest minute first, keeping their order', () => {
    const rows = told({ events: [event(5), event(59), event(60), event(130)] })
    expect(byMinute(rows).map(([minute, items]) => [minute, items.map((row) => row.ts)])).toEqual([
      ['09:17', [at(130)]],
      ['09:16', [at(60)]],
      ['09:15', [at(59), at(5)]],
    ])
  })
})
