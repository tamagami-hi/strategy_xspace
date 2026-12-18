import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, leg, parameter, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument, readDocument } from '../../src/builder/fromDocument'
import { inPlainWords } from '../../src/builder/plainWords'
import { VERSION_2 } from './version2'

type Row<T> = readonly [patch: Partial<T>, phrase: string]

const START = straddle()
const BREAKOUT = { ...START.breakout, start: '09:15:00', end: '09:30:00' }
const RANGE: Partial<Draft> = { entry: 'between', entryKind: 'range_breakout' }
const HYBRID: Partial<Draft> = { hybridActivation: '30', hybridBase: '150', hybridHard: '100' }

const LEGS: readonly Row<LegDraft>[] = [
  [{ action: 'buy' }, 'buy 1 lot ATM CE'],
  [{ instrument: 'future', slot: 'mid' }, 'sell 1 lot of the mid future'],
  [{ instrument: 'equity' }, 'sell 1 lot of the equity'],
  [{ side: 'PE' }, 'sell 1 lot ATM PE'],
  [{ lots: '3' }, 'sell 3 lots ATM CE'],
  [{ strike: 'OTM', steps: '2' }, 'OTM 2 CE'],
  [{ strike: 'offset', offset: '-2' }, 'ATM − 2 CE'],
  [{ strike: 'premium_range', premiumFrom: '90', premiumTo: '110' }, 'CE priced ₹90 to ₹110'],
  [{ strike: 'closest_premium', premiumRupees: '102' }, 'CE closest to ₹102'],
  [{ strike: 'closest_premium', premiumRupees: '5', premiumDeviation: '2' }, 'CE closest to ₹5, at most ₹2 off'],
  [{ strike: 'straddle_width', widthMultiplier: '0.5', widthDirection: 'down' }, 'CE at 0.5 × the straddle down'],
  [{ strike: 'closest_delta', delta: '0.25' }, 'CE of delta closest to 0.25'],
  [{ strike: 'delta_range', deltaFrom: '0.2', deltaTo: '0.3' }, 'CE of delta 0.2 to 0.3'],
  [{ strike: 'exact', strikeRupees: '25000' }, '₹25000 CE'],
  [{ strike: 'chain', chainMode: 'offset', offset: '2' }, 'ATM + 2 CE picked on the chain'],
  [{ strike: 'chain', chainMode: 'exact', strikeRupees: '25100' }, '₹25100 CE picked on the chain'],
  [{ floorKind: 'rupees', floorRupees: '30' }, 'waiting while it is priced under ₹30'],
  [{ stopKind: 'points', stopValue: '20' }, 'a ₹20 stop'],
  [{ targetKind: 'pct', targetValue: '50' }, 'a 50% target'],
  [{ trailXKind: 'pct', trailX: '10', trailYKind: 'points', trailY: '5' }, 'a stop trailing ₹5 a unit for every 10% move'],
  [{ trailXKind: 'points', trailX: '10', trailYKind: 'pct', trailY: '4', timedAfter: '30m' }, 'trails and locks only from 30m after its entry'],
  [{ lockAt: '20', lockProfit: '5', trailEvery: '10', trailBy: '4' }, 'a per-unit lock of ₹5 at ₹20, then ₹4 for every ₹10'],
  [{ checkOn: 'touch' }, 'checks its levels on the touch'],
  [{ checkOn: 'candle_close', checkTimeframe: '5m' }, "checks its levels on the 5m candle's close"],
  [{ reentryKind: 're_cost', reentryOn: 'stop_loss', reentries: '1' }, 're-enters once at cost after its stop'],
  [{ reentryKind: 're_asap_reverse', reentryOn: 'target', reentries: '2' }, 're-enters up to 2 times straight away, reversed, after its target'],
  [{ reentryKind: 're_momentum', reentryOn: 'both', reentries: '=tries' }, 're-enters up to parameter tries times on momentum after its stop or target'],
  [{ reentryKind: 're_cost_reverse', reentries: '' }, 're-enters an unset number of times at cost, reversed, after its stop'],
  [{ momentum: 'pct_up', momentumValue: '5' }, 'waits for its premium to rise 5%'],
  [{ momentum: 'points_down', momentumValue: '10' }, 'waits for its premium to fall ₹10'],
  [{ onStopLazy: ['lazy_1'] }, 'opens lazy_1 at its stop'],
  [{ onTargetLazy: ['lazy_1', 'lazy_2'] }, 'opens lazy_1 and lazy_2 at its target'],
]

const WHOLE: readonly Row<Draft>[] = [
  [{ underlying: 'SENSEX' }, 'on SENSEX'],
  [{ sessionStart: '09:30:00', sessionEnd: '15:00:00' }, 'Decides only between 09:30 and 15:00'],
  [{ holding: 'btst', exitNextDayAt: '09:20:00' }, 'Exits the next day at 09:20'],
  [{ holding: 'positional', entryDte: '4', exitDte: '0', exitAt: '15:15:00' }, 'Enters at DTE 4 and exits at DTE 0 at 15:15'],
  [{ entry: 'at', at: '09:25:00' }, 'at 09:25'],
  [{ entry: 'between', from: '09:20:00', to: '10:00:00' }, 'between 09:20 and 10:00'],
  [{ exitTime: '15:00:00' }, 'Exits at 15:00'],
  [{ decideOnBars: '5m' }, "deciding each entry at a 5m bar's close on its close prices"],
  [{ noReentryAfter: '14:30:00', legs: [{ ...leg('a', 'CE'), reentryKind: 're_cost', reentries: '1' }] }, 'no re-entry after 14:30'],
  [{ noReentryAfter: '14:40:00', overallReentryKind: 're_asap', overallReentries: '1' }, 'no re-entry after 14:40'],
  [{ noReentryAfter: '14:50:00', lazyLegs: [leg('lazy_1', 'PE')] }, 'no re-entry after 14:50'],
  [{ dte: [0] }, 'On DTE 0'],
  [{ dteEvery: true }, 'On every DTE'],
  [{ dte: [0], dteMore: '28' }, 'On DTE 0 and 28'],
  [{ dte: [0], dteBasis: 'session' }, 'On DTE 0 in trading sessions'],
  [{ weekdays: ['mon'] }, 'on mon'],
  [{ vixOp: 'above', vixValue: '15', vixAt: 'day_open' }, "when India VIX is above 15 at the day's open"],
  [{ regimes: { vix_bucket: ['low', 'mid'] } }, 'vix bucket low or mid'],
  [{ excludedDates: '2026-08-15' }, '1 date left out'],
  [{ entryKind: 'overall_momentum', entry: 'between', overallMove: 'points_up', overallMoveRupees: '20' }, 'once the combined premium moves up by ₹20'],
  [{ entryKind: 'condition', entry: 'between', expr: 'spot > 25000' }, 'when spot > 25000 turns true'],
  [{ entryKind: 'condition', entry: 'between', expr: 'spot > 25000', maxEntries: '3' }, 'at most 3 times a day'],
  [
    { entryKind: 'condition_sides', entry: 'between', sides: [{ id: 'side-1', expr: 'spot < 25000', open: ['pe_short'], maxEntries: '', exits: [], stopKind: 'none', stop: '' }] },
    'opening pe_short when spot < 25000 turns true',
  ],
  [
    {
      entryKind: 'condition_sides',
      entry: 'between',
      books: 'per_side',
      sides: [{ id: 'side-1', expr: 'spot < 25000', open: ['pe_short'], maxEntries: '1', exits: [{ expr: 'mtm < 0', exit: 'all' }], stopKind: 'none', stop: '' }],
    },
    'Side 1 enters at most once a day and closes its legs when mtm < 0 holds',
  ],
  [{ ...RANGE, breakout: BREAKOUT }, 'on a breakout of either end of the 09:15 to 09:30 range'],
  [{ ...RANGE, breakout: { ...BREAKOUT, side: 'high' } }, 'a breakout of the high of the 09:15 to 09:30 range'],
  [{ ...RANGE, breakout: { ...BREAKOUT, kind: 'btst' } }, 'drawn on the previous day'],
  [{ ...RANGE, breakout: { ...BREAKOUT, kind: 'positional', rangeDays: '3' } }, 'drawn on the previous 3 days'],
  [{ ...RANGE, breakout: { ...BREAKOUT, source: 'future', sourceSlot: 'far' } }, 'range of the far future'],
  [{ ...RANGE, breakout: { ...BREAKOUT, source: 'leg', sourceLeg: 'ce_short' } }, 'range of leg ce_short'],
  [{ ...RANGE, breakout: { ...BREAKOUT, bufferKind: 'points', buffer: '5' } }, 'past a buffer of ₹5'],
  [{ ...RANGE, breakout: { ...BREAKOUT, checkOn: 'candle_close', checkTimeframe: '5m' } }, "checked on the 5m candle's close"],
  [{ ...RANGE, breakout: { ...BREAKOUT, onHigh: ['ce_short'] } }, 'the high opening ce_short'],
  [{ ...RANGE, breakout: { ...BREAKOUT, onLow: ['pe_short'] } }, 'the low opening pe_short'],
  [{ ...RANGE, breakout: { ...BREAKOUT, stopAtRange: true } }, 'a stop at the opposite end of the range'],
  [{ oneAtATime: true, onePick: 'highest_premium', oneMaxEntries: '10' }, 'one position at a time, the richest premium first, up to 10 entries'],
  [{ exits: [{ expr: 'mtm < 0', exit: 'all' }] }, 'or when mtm < 0 holds'],
  [{ legs: [leg('only', 'CE')] }, 'Sell 1 lot ATM CE on NIFTY'],
  [{ lazyLegs: [{ ...leg('lazy_1', 'PE'), action: 'buy', targetKind: 'pct', targetValue: '50' }] }, 'Lazy leg lazy_1: buy 1 lot ATM PE, a 25% stop and a 50% target'],
  [{ overallStopKind: 'premium_pct', overallStop: '40' }, 'an overall stop at 40% of the combined premium'],
  [{ overallTargetKind: 'mtm', overallTarget: '3000' }, 'an overall target at ₹3000 of MTM profit'],
  [{ overallTrailX: '1000', overallTrailY: '500' }, 'the overall stop trails ₹500 for every ₹1000'],
  [{ overallLockAt: '3000', overallLockProfit: '1000', overallTrailEvery: '500', overallTrailBy: '250' }, 'the MTM locks ₹1000 at ₹3000, then ₹250 for every ₹500'],
  [{ dailyMaxLoss: '8000' }, 'the day ends at ₹8000 of loss'],
  [{ dailyMaxLoss: '8000', dailyMaxProfit: '9000' }, 'the day ends at ₹8000 of loss or ₹9000 of profit'],
  [{ overallCheckOn: 'candle_close', overallCheckTimeframe: '15m' }, "the MTM is checked on the 15m candle's close"],
  [{ overallReentryKind: 're_asap', overallReentryOn: 'both', overallReentries: '1' }, 'the whole strategy re-enters once straight away after its overall stop or target'],
  [{ trailToBreakeven: 'all_legs' }, "once a leg's stop is hit, every other leg's stop moves to its entry"],
  [{ trailToBreakeven: 'sl_legs_only' }, "once a leg's stop is hit, the stop of every other leg that has one moves to its entry"],
  [{ squareOff: 'complete' }, "a leg's stop or target squares off every leg"],
  [{ ...HYBRID, hybridMode: 'protect_profit' }, 'a hybrid stop that protects profit (activation 30%, base ₹150, hard ₹100)'],
  [{ ...HYBRID, hybridMode: 'cut_loss', hybridScaling: '2' }, 'a hybrid stop that cuts loss (activation 30%, base ₹150, hard ₹100, scaling ₹2)'],
  [{ ...HYBRID, hybridMode: 'cut_loss', hybridTrail: true, hybridTrailDistance: '25' }, 'hard ₹100, trailing ₹25 above the premium)'],
  [{ parameters: [{ ...parameter(), name: 'sl', value: '25' }] }, 'Sweeps may vary sl'],
  [{ slippage: '0.5' }, 'Slippage 0.5% of the premium'],
  [{ selectionPrice: 'mid' }, 'Strikes are chosen by the mid'],
  [{ onUnresolved: 'skip_leg' }, 'a leg that cannot be resolved is skipped'],
  [{ unfilledCancel: '30' }, 'an entry with a leg unfilled after 30 seconds is cancelled and what filled is closed'],
]

const NO_TRADE_CHANGES = ['name', 'description', 'underlyingKind', 'ruinLevel']
const LEG_NO_TRADE_CHANGES = ['id', 'pickedOn']

function said(draft: Partial<Draft>) {
  return inPlainWords({ ...START, ...draft }).join(' ')
}

function saved(draft: Partial<Draft>) {
  return inPlainWords(fromDocument(toDocument({ ...START, ...draft }))).join(' ')
}

describe('every setting that changes what is traded, in plain words', () => {
  it.each(LEGS)('says a leg with %o', (patch, phrase) => {
    const legs = [{ ...leg('a', 'CE'), ...patch }]
    expect(said({ legs }).toLowerCase()).toContain(phrase.toLowerCase())
    if (patch.strike !== 'offset') {
      expect(saved({ legs }).toLowerCase()).toContain(phrase.toLowerCase())
    }
  })

  it.each(WHOLE)('says a strategy with %o', (patch, phrase) => {
    expect(said(patch)).toContain(phrase)
    expect(saved(patch)).toContain(phrase)
  })

  it('leaves no field of the builder out of these tables', () => {
    const covered = (rows: readonly Row<Draft | LegDraft>[]) => new Set(rows.flatMap(([patch]) => Object.keys(patch)))
    const legKeys = covered(LEGS as readonly Row<Draft | LegDraft>[])
    expect(Object.keys(leg('a', 'CE')).filter((key) => !legKeys.has(key) && !LEG_NO_TRADE_CHANGES.includes(key))).toEqual([])
    const keys = covered(WHOLE as readonly Row<Draft | LegDraft>[])
    expect(Object.keys(START).filter((key) => !keys.has(key) && !NO_TRADE_CHANGES.includes(key))).toEqual([])
    const breakouts = WHOLE.flatMap(([patch]) => (patch.breakout ? [patch.breakout] : []))
    const set = Object.entries(START.breakout).filter(([key, value]) => breakouts.every((each) => each[key as keyof typeof each] === value))
    expect(set.map(([key]) => key)).toEqual([])
  })

  it('says each of them together, none lost when all are set', () => {
    const joined = LEGS.filter(([patch]) => !patch.strike && !patch.instrument).reduce((all, [patch]) => ({ ...all, ...patch }), {})
    const words = said({
      legs: [{ ...leg('a', 'CE'), ...joined }],
      lazyLegs: [leg('lazy_1', 'PE')],
      ...HYBRID,
      hybridMode: 'cut_loss',
      hybridScaling: '2',
      overallTrailX: '1000',
      overallTrailY: '500',
      dailyMaxLoss: '8000',
      overallReentryKind: 're_asap',
      overallReentryOn: 'both',
      overallReentries: '1',
      squareOff: 'complete',
      trailToBreakeven: 'all_legs',
      noReentryAfter: '14:30:00',
    })
    for (const phrase of [
      'a stop trailing',
      'a per-unit lock of ₹5 at ₹20',
      're-enters an unset number of times at cost, reversed',
      'waits for its premium to fall ₹10',
      'opens lazy_1 at its stop',
      'a hybrid stop that cuts loss',
      'the overall stop trails ₹500 for every ₹1000',
      'the day ends at ₹8000 of loss',
      'the whole strategy re-enters once straight away',
      'squares off every leg',
      "every other leg's stop moves to its entry",
      'no re-entry after 14:30',
    ]) {
      expect(words).toContain(phrase)
    }
  })

  it("names the re-entry of the operator's second version on each of its legs, and still reads and saves it unchanged", () => {
    const { draft, unread } = readDocument(VERSION_2)
    expect(unread).toEqual([])
    expect(toDocument(draft)).toEqual(VERSION_2)
    const words = inPlainWords(draft).join(' ')
    for (const [id, stop] of [
      ['ce_short', 75],
      ['pe_short', 75],
      ['leg_3', 25],
      ['leg_4', 25],
    ]) {
      expect(words.toLowerCase()).toContain(`leg ${id}: a ${stop}% stop, re-enters once at cost after its stop`)
    }
    expect(words).toContain('no re-entry after 14:30')
    expect(words).toContain('an overall stop at 100% of the combined premium')
  })

  it('says nothing of an overall stop when there is none', () => {
    expect(said({ overallStopKind: 'none' })).not.toMatch(/overall/)
    expect(said({ overallStop: '' })).not.toMatch(/overall/)
    expect(said({ overallStopKind: 'none', overallTargetKind: 'mtm', overallTarget: '3000' })).toContain(
      '; an overall target at ₹3000 of MTM profit.',
    )
  })

  it('reads a stored document with no re-entry as one that has none', () => {
    const document = toDocument({ ...START, legs: [leg('a', 'CE')] })
    expect(said(fromDocument(document))).not.toMatch(/re-ent/)
  })
})
