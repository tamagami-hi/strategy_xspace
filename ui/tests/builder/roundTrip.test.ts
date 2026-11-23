import { describe, expect, it } from 'vitest'
import { type Draft, leg, parameter, straddle, toDocument } from '../../src/builder/draft'
import { differences, fromDocument, readDocument } from '../../src/builder/fromDocument'
import { DRAFTS, LEG_RISK, STRIKES } from './drafts'
import { EXAMPLE_A, EXAMPLE_B } from './examples'

function again(draft: Draft) {
  const written = toDocument(draft)
  expect(toDocument(fromDocument(written))).toEqual(written)
}

describe('fromDocument, the reverse of toDocument', () => {
  it("reads today's straddle back", () => {
    again(straddle())
    expect(fromDocument(toDocument(straddle()))).toEqual(straddle())
  })

  it.each(STRIKES)('reads back the leg %o', (patch) => {
    again({ ...straddle(), legs: [{ ...leg('a', 'CE'), ...patch }] })
  })

  it.each(LEG_RISK)('reads back the risk %o', (patch) => {
    again({ ...straddle(), legs: [{ ...leg('a', 'CE'), ...patch }] })
  })

  it.each(DRAFTS)('reads back %o', (patch) => {
    again({ ...straddle(), ...patch })
  })

  it('reads back no overall stop as none, and a leg with no re-entry as none', () => {
    const draft: Draft = { ...straddle(), overallStopKind: 'none', overallStop: '' }
    expect(fromDocument(toDocument(draft))).toEqual(draft)
  })

  it('keeps a stored re-entry as it was saved, one that never re-enters among them', () => {
    const legs = [{ ...leg('a', 'CE'), reentryKind: 're_cost' as const, reentries: '0' }]
    const stored = toDocument({ ...straddle(), legs })
    expect(stored.legs[0].reentry).toEqual({ on: 'stop_loss', type: 're_cost', max_count: 0 })
    expect(readDocument(stored).unread).toEqual([])
    expect(fromDocument(stored).legs[0]).toMatchObject({ reentryKind: 're_cost', reentries: '0' })
  })

  it('reads back a range breakout from each source', () => {
    const base = straddle().breakout
    const entry = { entryKind: 'range_breakout', entry: 'between' } as const
    const filled = { ...base, start: '09:15:00', end: '09:30:00', onHigh: ['ce_short'], onLow: ['pe_short'], stopAtRange: true }
    again({ ...straddle(), ...entry, breakout: { ...filled, bufferKind: 'points', buffer: '5' } })
    again({ ...straddle(), ...entry, breakout: { ...filled, source: 'future', sourceSlot: 'far', bufferKind: 'pct', buffer: '0.5' } })
    again({ ...straddle(), ...entry, breakout: { ...filled, source: 'leg', sourceLeg: 'ce_short', kind: 'positional', rangeDays: '3' } })
    again({ ...straddle(), ...entry, breakout: { ...filled, kind: 'btst', checkOn: 'candle_close', checkTimeframe: '1m', side: 'low' } })
  })

  it('reads back a simple momentum entry as what the form chose', () => {
    const draft: Draft = {
      ...straddle(),
      entryKind: 'momentum',
      entry: 'between',
      legs: [{ ...leg('a', 'CE'), momentum: 'pct_up', momentumValue: '10' }],
    }
    expect(fromDocument(toDocument(draft)).entryKind).toBe('momentum')
  })

  it('reads back lazy legs, their links, and the parameters', () => {
    again({
      ...straddle(),
      legs: [{ ...leg('a', 'CE'), onStopLazy: ['lazy_1'], onTargetLazy: ['lazy_1'] }],
      lazyLegs: [{ ...leg('lazy_1', 'PE'), strike: 'closest_delta', delta: '0.3' }],
      parameters: [
        { ...parameter(), name: 'sl', value: '25', sweep: 'range', from: '15', to: '40', step: '5' },
        { ...parameter(), name: 'at', value: '09:20:00', sweep: 'values', values: '09:20:00, 09:30:00' },
        { ...parameter(), name: 'n', value: '2' },
      ],
    })
  })

  it("holds the worked examples of the spec whole, B's null overall risk being the same empty rules", () => {
    expect(readDocument(EXAMPLE_A).unread).toEqual([])
    expect(readDocument(EXAMPLE_B).unread).toEqual([])
    expect(readDocument(EXAMPLE_A).draft.parameters.map((each) => each.name)).toEqual(['sl_pct'])
    expect(readDocument(EXAMPLE_B).draft.entryKind).toBe('condition')
  })
})

describe('what the form cannot hold', () => {
  const written = toDocument(straddle())

  it('names a field the form has no place for, never dropping it silently', () => {
    const hybrid = { ...written, overall_risk: { ...written.overall_risk, hybrid_stop_loss: { mode: 'x' } } }
    expect(readDocument(hybrid).unread).toEqual(['/overall_risk/hybrid_stop_loss'])
    const origin = { ...written, filters: { ...written.filters, vix: { op: 'above', value_x100: 1500, at: 'entry', origin: 'BANKNIFTY' } } }
    expect(readDocument(origin).unread).toEqual(['/filters/vix/origin'])
    expect(readDocument({ ...written, later: 1 }).unread).toEqual(['/later'])
    const sunday = { ...written, filters: { ...written.filters, weekdays: ['sun'] } }
    expect(readDocument(sunday).unread).toEqual(['/filters/weekdays/0'])
  })

  it('takes a null and an absent key as the same', () => {
    expect(differences({ a: null, b: 1 }, { b: 1, c: undefined })).toEqual([])
    expect(differences({ a: [1, 2] }, { a: [1] })).toEqual(['/a/1'])
    expect(differences({ a: { b: 1 } }, { a: 1 })).toEqual(['/a'])
  })

  it('survives a document of any shape', () => {
    expect(readDocument(null).unread).not.toEqual([])
    expect(readDocument('text').unread).toEqual([''])
    expect(readDocument({ legs: 'none', filters: 3, entry: [], overall_risk: 'x' }).unread).not.toEqual([])
  })
})
