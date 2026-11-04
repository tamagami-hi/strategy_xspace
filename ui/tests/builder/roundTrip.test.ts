import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, bound, leg, parameter, straddle, toDocument } from '../../src/builder/draft'
import { differences, fromDocument, readDocument } from '../../src/builder/fromDocument'
import { EXAMPLE_A, EXAMPLE_B } from './examples'

function again(draft: Draft) {
  const written = toDocument(draft)
  expect(toDocument(fromDocument(written))).toEqual(written)
}

const STRIKES: Partial<LegDraft>[] = [
  { strike: 'ITM', steps: '3' },
  { strike: 'OTM', steps: '20' },
  { strike: 'offset', offset: '-2' },
  { strike: 'offset', offset: '2', side: 'PE' },
  { strike: 'premium_range', premiumFrom: '90.5', premiumTo: '110' },
  { strike: 'closest_premium', premiumRupees: '102.25' },
  { strike: 'premium_gte', premiumRupees: '50' },
  { strike: 'premium_lte', premiumRupees: '50' },
  { strike: 'straddle_width', widthMultiplier: '0.5', widthDirection: 'down' },
  { strike: 'closest_delta', delta: '0.25' },
  { strike: 'delta_range', deltaFrom: '0.2', deltaTo: '0.3' },
  { strike: 'exact', strikeRupees: '25000' },
  { strike: 'chain', chainMode: 'offset', offset: '2', pickedOn: '2026-10-30T09:20:00' },
  { strike: 'chain', chainMode: 'exact', strikeRupees: '25000', pickedOn: '2026-10-30T09:20:00' },
  { instrument: 'future', slot: 'mid' },
  { instrument: 'equity' },
]

const LEG_RISK: Partial<LegDraft>[] = [
  { stopKind: 'none', stopValue: '', reentries: '0' },
  { stopKind: 'points', stopValue: '20.5', targetKind: 'pct', targetValue: '50' },
  { stopKind: 'premium', stopValue: '150', targetKind: 'expr', targetValue: '2 * atr(bar(spot, "5m"), 14)' },
  { trailXKind: 'pct', trailX: '10', trailYKind: 'points', trailY: '5', timedAfter: '30m' },
  { trailXKind: 'points', trailX: '10', trailYKind: 'pct', trailY: '5' },
  { lockAt: '20', lockProfit: '5', trailEvery: '10', trailBy: '5' },
  { checkOn: 'touch' },
  { checkOn: 'candle_close', checkTimeframe: '5m' },
  { reentries: '2', reentryKind: 're_momentum_reverse', reentryOn: 'both' },
  { momentum: 'pct_up', momentumValue: '5' },
  { momentum: 'points_down', momentumValue: '10.5' },
  { lots: bound('n'), stopValue: bound('sl'), reentries: bound('tries') },
]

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

  it.each<Partial<Draft>>([
    { underlying: 'M&M', underlyingKind: 'stock' },
    { sessionStart: '09:30:00', sessionEnd: '15:00:00' },
    { holding: 'btst', exitNextDayAt: '09:20:00' },
    { holding: 'positional', entryDte: '4', exitDte: '0', exitAt: bound('out') },
    { entry: 'between', from: '09:20:00', to: bound('late') },
    { noReentryAfter: '' },
    { dte: [0, 3], dteMore: '7, 28' },
    { dteEvery: true },
    { dte: [] },
    { weekdays: ['mon', 'fri'] },
    { vixOp: 'above', vixValue: '14.5', vixAt: 'day_open' },
    { regimes: { vix_bucket: ['low'], trend: ['up', 'flat'] } },
    { excludedDates: '2026-01-26, 2026-08-15' },
    { entryKind: 'overall_momentum', entry: 'between', overallMove: 'points_up', overallMoveRupees: '20' },
    { entryKind: 'condition', entry: 'between', expr: 'spot > 25000', maxEntries: '3' },
    { exits: [{ expr: 'mtm < 0', exit: 'all' }] },
    { overallStopKind: 'premium_pct', overallStop: '40' },
    { overallStop: '', overallTargetKind: 'mtm', overallTarget: '3000' },
    { overallTargetKind: 'premium_pct', overallTarget: '60' },
    { overallTrailX: '1000', overallTrailY: '500' },
    { overallLockAt: '3000', overallLockProfit: '1000', overallTrailEvery: '500', overallTrailBy: '250' },
    { dailyMaxLoss: '8000' },
    { dailyMaxLoss: '8000', dailyMaxProfit: '9000.5' },
    { overallCheckOn: 'candle_close', overallCheckTimeframe: '15m' },
    { overallReentryKind: 're_asap', overallReentryOn: 'target', overallReentries: '1' },
    { trailToBreakeven: 'sl_legs_only' },
    { squareOff: 'complete', selectionPrice: 'mid', onUnresolved: 'skip_leg' },
    { slippage: '0.5' },
    { ruinLevel: '12.5' },
    { ruinLevel: '100' },
  ])('reads back %o', (patch) => {
    again({ ...straddle(), ...patch })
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
