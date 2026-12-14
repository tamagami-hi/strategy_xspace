import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, bound, leg, straddle, toDocument } from '../../src/builder/draft'

function edited(patch: Partial<Draft>) {
  return toDocument({ ...straddle(), ...patch })
}

function ruleOf(patch: Partial<LegDraft>) {
  return edited({ legs: [{ ...leg('a', 'CE'), ...patch }] }).legs[0]
}

describe('the document of the top level', () => {
  it('writes a stock as a symbol and an index as a name, never an exchange', () => {
    expect(edited({ underlying: 'M&M', underlyingKind: 'stock' }).underlying).toEqual({ type: 'stock', symbol: 'M&M' })
    expect(edited({ underlying: 'SENSEX', underlyingKind: 'index' }).underlying).toEqual({ type: 'index', name: 'SENSEX' })
  })

  it('writes the session typed', () => {
    expect(edited({ sessionStart: '09:30', sessionEnd: '15:00:00' }).session).toEqual({ start: '09:30:00', end: '15:00:00' })
  })

  it('writes an intraday, a BTST and a positional strategy, the exit time only for intraday', () => {
    expect(edited({}).strategy_type).toEqual({ type: 'intraday' })
    const btst = edited({ holding: 'btst', exitNextDayAt: '09:20' })
    expect(btst.strategy_type).toEqual({ type: 'btst', exit_next_day_at: '09:20:00' })
    expect(btst.timing.exit_time).toBeNull()
    const positional = edited({ holding: 'positional', entryDte: '4', exitDte: '0', exitAt: '15:15:00' })
    expect(positional.strategy_type).toEqual({ type: 'positional', entry_dte: 4, exit_dte: 0, exit_at: '15:15:00' })
    expect(positional.timing.exit_time).toBeNull()
  })

  it('writes the regimes kept, null when none', () => {
    expect(edited({}).filters.regimes).toBeNull()
    expect(edited({ regimes: { vix_bucket: ['low', 'mid'], trend: [] } }).filters.regimes).toEqual({ vix_bucket: ['low', 'mid'] })
  })
})

describe('the entry document', () => {
  it('writes simple momentum as at_time, the wait being on the leg', () => {
    expect(edited({ entryKind: 'momentum' }).entry).toEqual({ type: 'at_time' })
  })

  it('writes overall momentum on the combined premium', () => {
    const entry = edited({ entryKind: 'overall_momentum', overallMove: 'points_down', overallMoveRupees: '20' }).entry
    expect(entry).toEqual({ type: 'overall_momentum', on: 'combined_premium', move: 'points_down', value_paise: 2000 })
  })

  it('writes a range breakout as the spec writes it', () => {
    const breakout = {
      ...straddle().breakout,
      start: '09:15',
      end: '09:30:00',
      side: 'either' as const,
      bufferKind: 'points' as const,
      buffer: '5',
      onHigh: ['ce_short'],
      onLow: ['pe_short'],
      stopAtRange: true,
    }
    expect(edited({ entryKind: 'range_breakout', breakout }).entry).toEqual({
      type: 'range_breakout',
      kind: 'intraday',
      source: 'spot',
      range_start: '09:15:00',
      range_end: '09:30:00',
      breakout: 'either',
      buffer: { type: 'points', value_paise: 500 },
      on_high: { open: ['ce_short'] },
      on_low: { open: ['pe_short'] },
      stop_loss_at_range: 'opposite_end',
      check_on: { type: 'ltp' },
    })
  })

  it("writes a breakout's other sources, its percent buffer and its days", () => {
    const base = straddle().breakout
    const future = edited({
      entryKind: 'range_breakout',
      breakout: { ...base, source: 'future', sourceSlot: 'mid', bufferKind: 'pct', buffer: '0.5', kind: 'positional', rangeDays: '3' },
    }).entry
    expect(future).toMatchObject({
      source: { future: 'mid' },
      buffer: { type: 'pct', value: 0.5 },
      kind: 'positional',
      range_days: 3,
      stop_loss_at_range: null,
    })
    const onLeg = edited({ entryKind: 'range_breakout', breakout: { ...base, source: 'leg', sourceLeg: 'ce_short' } }).entry
    expect(onLeg).toMatchObject({ source: { leg: 'ce_short' }, buffer: null })
    expect(onLeg).not.toHaveProperty('range_days')
  })

  it('writes a condition and its exit conditions', () => {
    const made = edited({
      entryKind: 'condition',
      expr: 'spot > 25000',
      maxEntries: '3',
      exits: [{ expr: 'time > 15:00:00', exit: 'all' }],
    })
    expect(made.entry).toEqual({ type: 'condition', expr: 'spot > 25000', max_entries: 3 })
    expect(made.exit_conditions).toEqual([{ expr: 'time > 15:00:00', exit: 'all' }])
  })
})

describe('the leg document', () => {
  it('writes a future with its slot and an equity leg, neither with a strike', () => {
    expect(ruleOf({ instrument: 'future', slot: 'far' })).toMatchObject({ instrument: { type: 'future', slot: 'far' }, strike: null })
    expect(ruleOf({ instrument: 'equity' })).toMatchObject({ instrument: { type: 'equity' }, strike: null })
  })

  it.each<[Partial<LegDraft>, unknown]>([
    [{ strike: 'premium_range', premiumFrom: '90', premiumTo: '110.5' }, { type: 'premium_range', lower_paise: 9000, upper_paise: 11050 }],
    [{ strike: 'closest_premium', premiumRupees: '102' }, { type: 'closest_premium', target_paise: 10200 }],
    [{ strike: 'closest_premium', premiumRupees: '5', premiumDeviation: '2.5' }, { type: 'closest_premium', target_paise: 500, max_deviation_paise: 250 }],
    [{ strike: 'premium_gte', premiumRupees: '50' }, { type: 'premium_gte', threshold_paise: 5000 }],
    [{ strike: 'premium_lte', premiumRupees: '50' }, { type: 'premium_lte', threshold_paise: 5000 }],
    [{ strike: 'straddle_width', widthMultiplier: '0.5', widthDirection: 'down' }, { type: 'straddle_width', multiplier: 0.5, direction: 'down' }],
    [{ strike: 'closest_delta', delta: '0.25' }, { type: 'closest_delta', target: 0.25 }],
    [{ strike: 'delta_range', deltaFrom: '0.2', deltaTo: '0.3' }, { type: 'delta_range', lower: 0.2, upper: 0.3 }],
    [{ strike: 'chain', chainMode: 'offset', offset: '-2', pickedOn: '2026-10-30T09:20:00' }, { type: 'chain_pick', mode: 'offset', steps: -2, picked_on: '2026-10-30T09:20:00' }],
    [{ strike: 'chain', chainMode: 'exact', strikeRupees: '25000', pickedOn: '2026-10-30T09:20:00' }, { type: 'chain_pick', mode: 'exact', strike_paise: 2500000, picked_on: '2026-10-30T09:20:00' }],
  ])('writes the strike rule %o', (patch, rule) => {
    expect(ruleOf(patch).strike).toEqual(rule)
  })

  it('writes ATM ± n as the listed strikes away, ITM below ATM for a CE and above it for a PE', () => {
    expect(ruleOf({ strike: 'offset', offset: '2', side: 'CE' }).strike).toEqual({ type: 'strike_type', selection: 'OTM2' })
    expect(ruleOf({ strike: 'offset', offset: '-2', side: 'CE' }).strike).toEqual({ type: 'strike_type', selection: 'ITM2' })
    expect(ruleOf({ strike: 'offset', offset: '+3', side: 'PE' }).strike).toEqual({ type: 'strike_type', selection: 'ITM3' })
    expect(ruleOf({ strike: 'offset', offset: '-3', side: 'PE' }).strike).toEqual({ type: 'strike_type', selection: 'OTM3' })
    expect(ruleOf({ strike: 'offset', offset: '0', side: 'PE' }).strike).toEqual({ type: 'strike_type', selection: 'ATM' })
    expect(ruleOf({ strike: 'offset', offset: 'x' }).strike).toEqual({ type: 'strike_type', selection: 'x' })
  })

  it('writes the premium level and the distance from an expression', () => {
    const risk = ruleOf({ stopKind: 'expr', stopValue: '2 * atr(bar(spot, "5m"), 14)', targetKind: 'premium', targetValue: '60' }).risk
    expect(risk.stop_loss).toEqual({ type: 'expr_at_entry', expr: '2 * atr(bar(spot, "5m"), 14)', as: 'points' })
    expect(risk.target).toEqual({ type: 'premium', level_paise: 6000 })
  })

  it('writes trailing, its start, lock-and-trail and a candle close', () => {
    const risk = ruleOf({
      trailXKind: 'pct',
      trailX: '10',
      trailYKind: 'points',
      trailY: '5',
      timedAfter: '30m',
      lockAt: '20',
      lockProfit: '5',
      trailEvery: '10',
      trailBy: '5',
      checkOn: 'candle_close',
      checkTimeframe: '5m',
    }).risk
    expect(risk.trailing).toEqual({ x: { type: 'pct', value: 10 }, y: { type: 'points', value_paise: 500 } })
    expect(risk.timed_trailing).toEqual({ start_after: '30m' })
    expect(risk.lock_and_trail).toEqual({ lock_at_paise: 2000, lock_profit_paise: 500, trail_every_paise: 1000, trail_by_paise: 500 })
    expect(risk.check_on).toEqual({ type: 'candle_close', timeframe: '5m' })
  })

  it('writes the re-entry kind, what it follows and its count', () => {
    expect(ruleOf({ reentries: '2', reentryKind: 're_asap_reverse', reentryOn: 'both' }).reentry).toEqual({
      on: 'both',
      type: 're_asap_reverse',
      max_count: 2,
    })
  })

  it('writes the lazy legs and the links that open them', () => {
    const made = edited({
      legs: [{ ...leg('a', 'CE'), onStopLazy: ['lazy_1'], onTargetLazy: ['lazy_1'] }],
      lazyLegs: [leg('lazy_1', 'PE')],
    })
    expect(made.legs[0].on_stop_loss).toEqual({ open_lazy: ['lazy_1'] })
    expect(made.legs[0].on_target).toEqual({ open_lazy: ['lazy_1'] })
    expect(made.lazy_legs.map((each) => each.id)).toEqual(['lazy_1'])
  })
})

describe('the overall document', () => {
  it('writes the stop and the target in rupees of MTM or % of the combined premium', () => {
    const mtm = edited({ overallTargetKind: 'mtm', overallTarget: '3000' }).overall_risk
    expect(mtm.target).toEqual({ type: 'mtm', value_paise: 300000 })
    const premium = edited({
      overallStopKind: 'premium_pct',
      overallStop: '40',
      overallTargetKind: 'premium_pct',
      overallTarget: '60',
    }).overall_risk
    expect(premium.stop_loss).toEqual({ type: 'premium_pct', value: 40 })
    expect(premium.target).toEqual({ type: 'premium_pct', value: 60 })
  })

  it('writes trailing, lock-and-trail and the daily limits, null when empty', () => {
    expect(edited({}).overall_risk).toMatchObject({ target: null, trailing: null, lock_and_trail: null, daily_limits: null })
    const made = edited({
      overallTrailX: '1000',
      overallTrailY: '500',
      overallLockAt: '3000',
      overallLockProfit: '1000',
      overallTrailEvery: '500',
      overallTrailBy: '250',
      dailyMaxLoss: '8000',
    }).overall_risk
    expect(made.trailing).toEqual({ x_paise: 100000, y_paise: 50000 })
    expect(made.lock_and_trail).toEqual({ lock_at_paise: 300000, lock_profit_paise: 100000, trail_every_paise: 50000, trail_by_paise: 25000 })
    expect(made.daily_limits).toEqual({ max_loss_paise: 800000, max_profit_paise: null })
  })

  it('writes the overall re-entry and trail to breakeven', () => {
    const made = edited({ overallReentryKind: 're_asap', overallReentryOn: 'stop_loss', overallReentries: '1', trailToBreakeven: 'all_legs' })
    expect(made.overall_reentry).toEqual({ on: 'stop_loss', type: 're_asap', max_count: 1 })
    expect(made.leg_settings).toEqual({ square_off: 'partial', trail_to_breakeven: { mode: 'all_legs' } })
    expect(edited({}).overall_reentry).toBeNull()
  })
})

describe('the parameters', () => {
  it('writes a name, its value and the values a sweep may try', () => {
    const made = edited({
      parameters: [
        { name: 'sl_pct', value: '25', sweep: 'range', values: '', from: '15', to: '40', step: '5' },
        { name: 'entry_time', value: '09:20:00', sweep: 'values', values: '09:20:00, 09:30:00', from: '', to: '', step: '' },
        { name: 'lots', value: '2', sweep: 'none', values: '', from: '', to: '', step: '' },
      ],
    })
    expect(made.parameters).toEqual({
      sl_pct: { value: 25, sweep: { from: 15, to: 40, step: 5 } },
      entry_time: { value: '09:20:00', sweep: { values: ['09:20:00', '09:30:00'] } },
      lots: { value: 2, sweep: null },
    })
  })

  it('writes {"param":…} in place of a number or a time, wherever a field is bound', () => {
    const sl = bound('sl_pct')
    const bare = leg('a', 'CE')
    const made = edited({
      at: bound('entry_time'),
      exitTime: bound('exit'),
      overallStop: bound('stop'),
      legs: [{ ...bare, lots: bound('n'), stopValue: sl, reentryKind: 're_cost', reentries: bound('tries'), strike: 'exact', strikeRupees: bound('strike') }],
    })
    expect(made.timing.entry).toEqual({ at: { param: 'entry_time' } })
    expect(made.timing.exit_time).toEqual({ param: 'exit' })
    expect(made.overall_risk.stop_loss).toEqual({ type: 'mtm', value_paise: { param: 'stop' } })
    expect(made.legs[0].lots).toEqual({ param: 'n' })
    expect(made.legs[0].risk.stop_loss).toEqual({ type: 'pct', value: { param: 'sl_pct' } })
    expect(made.legs[0].reentry).toEqual({ on: 'stop_loss', type: 're_cost', max_count: { param: 'tries' } })
    expect(made.legs[0].strike).toEqual({ type: 'exact_strike', strike_paise: { param: 'strike' } })
  })

  it("writes {\"param\":…} for a chain pick's steps and a start delay, as the engine reads both", () => {
    const lock = { lockAt: '20', lockProfit: '5', trailEvery: '10', trailBy: '5' }
    const picked = { strike: 'chain' as const, chainMode: 'offset' as const, offset: bound('away'), pickedOn: '2026-10-30T09:20:00' }
    const made = edited({ legs: [{ ...leg('a', 'CE'), ...picked, ...lock, timedAfter: bound('delay') }] })
    expect(made.legs[0].strike).toEqual({ type: 'chain_pick', mode: 'offset', steps: { param: 'away' }, picked_on: '2026-10-30T09:20:00' })
    expect(made.legs[0].risk.timed_trailing).toEqual({ start_after: { param: 'delay' } })
  })
})
