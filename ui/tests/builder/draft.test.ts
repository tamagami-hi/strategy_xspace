import { describe, expect, it } from 'vitest'
import { type Draft, leg, notDates, number, paise, seconds, straddle, toDocument } from '../../src/builder/draft'

const EXAMPLE_A_CE_LEG = {
  id: 'ce_short',
  instrument: { type: 'option', side: 'CE' },
  action: 'sell',
  lots: 1,
  strike: { type: 'strike_type', selection: 'ATM' },
  risk: {
    stop_loss: { type: 'pct', value: 25 },
    target: null,
    trailing: null,
    timed_trailing: null,
    lock_and_trail: null,
    check_on: { type: 'ltp' },
  },
  reentry: null,
  momentum: null,
  on_stop_loss: { open_lazy: [] },
  on_target: { open_lazy: [] },
}

function edited(patch: Partial<Draft>) {
  return toDocument({ ...straddle(), ...patch })
}

describe('the builder document', () => {
  it("writes the starting straddle: its timing, filters, legs, overall stop and session", () => {
    const document = toDocument(straddle())
    expect(document.underlying).toEqual({ type: 'index', name: 'NIFTY' })
    expect(document.timing).toEqual({ entry: { at: '09:20:00' }, exit_time: '15:15:00', no_reentry_after: null })
    expect(document.filters).toEqual({
      dte: [0, 1, 2, 3, 4, 5, 6],
      weekdays: null,
      vix: null,
      regimes: null,
      excluded_dates: null,
    })
    expect(document.legs[0]).toEqual(EXAMPLE_A_CE_LEG)
    expect(document.legs[1]).toEqual({ ...EXAMPLE_A_CE_LEG, id: 'pe_short', instrument: { type: 'option', side: 'PE' } })
    expect(document.overall_risk.stop_loss).toEqual({ type: 'mtm', value_paise: -600000 })
    expect(document.slippage).toEqual({ pct_of_premium: null })
    expect(document.entry).toEqual({ type: 'at_time' })
  })

  it('re-enters no leg until its owner chooses a kind, whether it starts there, is added or is lazy (rule 7)', () => {
    const draft = { ...straddle(), legs: [...straddle().legs, leg('leg_3', 'CE')], lazyLegs: [leg('lazy_4', 'PE')] }
    const made = toDocument(draft)
    expect([...made.legs, ...made.lazy_legs].map((each) => each.reentry)).toEqual([null, null, null, null])
    expect(made.overall_reentry).toBeNull()
    expect(made.timing.no_reentry_after).toBeNull()
  })

  it('writes a kind chosen with no count as it is, for the server to name', () => {
    const chosen = edited({ legs: [{ ...leg('a', 'CE'), reentryKind: 're_cost' }] }).legs[0]
    expect(chosen.reentry).toEqual({ on: 'stop_loss', type: 're_cost', max_count: null })
  })

  it('writes no overall stop as null, with the rest of the overall risk as set', () => {
    const made = edited({
      overallStopKind: 'none',
      overallTargetKind: 'mtm',
      overallTarget: '3000',
      overallLockAt: '3000',
      overallLockProfit: '1000',
      overallTrailEvery: '500',
      overallTrailBy: '250',
      dailyMaxLoss: '8000',
      hybridMode: 'protect_profit',
      hybridActivation: '30',
      hybridBase: '150',
      hybridHard: '100',
    }).overall_risk
    expect(made).toEqual({
      stop_loss: null,
      target: { type: 'mtm', value_paise: 300000 },
      trailing: null,
      lock_and_trail: { lock_at_paise: 300000, lock_profit_paise: 100000, trail_every_paise: 50000, trail_by_paise: 25000 },
      daily_limits: { max_loss_paise: 800000, max_profit_paise: null },
      hybrid_stop_loss: {
        mode: 'protect_profit',
        activation_decay_percent: 30,
        base_sl: 15000,
        hard_sl: 10000,
        trail_down_with_profit: false,
      },
      check_on: { type: 'ltp' },
    })
  })

  it('the entry switch writes an "at" and a "between" document', () => {
    expect(edited({ entry: 'at', at: '09:25' }).timing.entry).toEqual({ at: '09:25:00' })
    expect(edited({ entry: 'between', from: '09:20', to: '09:45:30' }).timing.entry).toEqual({
      between: ['09:20:00', '09:45:30'],
    })
    expect(seconds('10:00')).toBe('10:00:00')
  })

  it('writes the filters an intraday run keeps as its base view', () => {
    const filters = edited({ dte: [3, 0], weekdays: ['fri', 'mon'], vixOp: 'above', vixValue: '14.5', vixAt: 'day_open' })
      .filters
    expect(filters.dte).toEqual([0, 3])
    expect(filters.weekdays).toEqual(['mon', 'fri'])
    expect(filters.vix).toEqual({ op: 'above', value_x100: 1450, at: 'day_open' })
    expect(edited({ slippage: '0.5' }).slippage).toEqual({ pct_of_premium: 0.5 })
    expect(edited({ overallStop: '' }).overall_risk.stop_loss).toBeNull()
  })

  it('writes every DTE as null, and further DTEs typed joined to the chosen ones', () => {
    expect(edited({ dteEvery: true }).filters.dte).toBeNull()
    expect(edited({ dte: [1, 0], dteMore: '28, 7 7 1' }).filters.dte).toEqual([0, 1, 7, 28])
    expect(edited({ dte: [0], dteMore: '41 x x' }).filters.dte).toEqual([0, 41, 'x'])
  })

  it('writes the excluded dates sorted and once each, null when none, and keeps text that is no date', () => {
    expect(edited({ excludedDates: '2026-08-15, 2026-01-26\n2026-08-15' }).filters.excluded_dates).toEqual([
      '2026-01-26',
      '2026-08-15',
    ])
    expect(edited({ excludedDates: ' , ' }).filters.excluded_dates).toBeNull()
    expect(edited({ excludedDates: '2026-02-30 26-01-2026' }).filters.excluded_dates).toEqual(['2026-02-30', '26-01-2026'])
    expect(notDates('2026-02-30, 2026-08-15 26-01-2026 2024-02-29')).toEqual(['2026-02-30', '26-01-2026'])
  })

  it('writes each strike rule, level and momentum in its unit', () => {
    const exact = {
      ...leg('a', 'PE'),
      action: 'buy' as const,
      strike: 'exact' as const,
      strikeRupees: '25000',
      stopKind: 'points' as const,
      stopValue: '20.5',
      targetKind: 'pct' as const,
      targetValue: '50',
      checkOn: 'touch' as const,
    }
    const away = { ...leg('b', 'CE'), strike: 'OTM' as const, steps: '2', momentum: 'points_down' as const, momentumValue: '10' }
    const [first, second] = edited({ legs: [exact, away] }).legs
    expect(first.action).toBe('buy')
    expect(first.strike).toEqual({ type: 'exact_strike', strike_paise: 2500000 })
    expect(first.risk.stop_loss).toEqual({ type: 'points', value_paise: 2050 })
    expect(first.risk.target).toEqual({ type: 'pct', value: 50 })
    expect(first.risk.check_on).toEqual({ type: 'touch' })
    expect(first.reentry).toBeNull()
    expect(second.strike).toEqual({ type: 'strike_type', selection: 'OTM2' })
    expect(second.momentum).toEqual({ type: 'points_down', value: 1000 })
    const percent = edited({ legs: [{ ...away, strike: 'ITM', steps: '3', momentum: 'pct_up', momentumValue: '5' }] })
    expect(percent.legs[0].strike).toEqual({ type: 'strike_type', selection: 'ITM3' })
    expect(percent.legs[0].momentum).toEqual({ type: 'pct_up', value: 5 })
  })

  it('sends text that is no number as it is, for the server to name', () => {
    expect(number(' 12 ')).toBe(12)
    expect(number('')).toBeNull()
    expect(number('twelve')).toBe('twelve')
    expect(paise('1.005')).toBe('1.005')
    expect(paise('20.5')).toBe(2050)
    expect(paise('-3.25')).toBe(-325)
    expect(paise('25000')).toBe(2500000)
    expect(paise('x')).toBe('x')
    expect(edited({ vixOp: 'below', vixValue: 'high' }).filters.vix).toEqual({ op: 'below', value_x100: 'high', at: 'entry' })
  })
})
