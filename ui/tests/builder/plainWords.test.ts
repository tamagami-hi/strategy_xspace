import { describe, expect, it } from 'vitest'
import { type Draft, leg, parameter, straddle } from '../../src/builder/draft'
import { inPlainWords } from '../../src/builder/plainWords'

function words(patch: Partial<Draft> = {}) {
  return inPlainWords({ ...straddle(), ...patch })
}

describe('the strategy in plain words', () => {
  it('says the straddle as a person would', () => {
    expect(words()).toEqual([
      'Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY at 09:20.',
      'A 25% stop on each leg; an overall stop at ₹6000 of MTM loss.',
      'Exits at 15:15.',
      'On DTE 0 to 6, every weekday.',
      'Strikes are chosen by LTP; a leg that cannot be resolved skips the day.',
      'Slippage unset.',
    ])
  })

  it('names each leg its own strike, lots, side and risk', () => {
    const base = straddle()
    const legs = [
      { ...leg('a', 'CE'), action: 'buy' as const, lots: '2', strike: 'OTM' as const, steps: '2', stopKind: 'points' as const, stopValue: '20' },
      { ...leg('b', 'PE'), strike: 'closest_premium' as const, premiumRupees: '102', targetKind: 'pct' as const, targetValue: '50' },
      { ...leg('c', 'CE'), instrument: 'future' as const, stopKind: 'none' as const },
    ]
    expect(words({ ...base, legs })).toEqual([
      'Buy 2 lots OTM 2 CE, sell 1 lot PE closest to ₹102 and sell 1 lot of the current future on NIFTY at 09:20.',
      'Leg a: a ₹20 stop; leg b: a 25% stop and a 50% target; leg c: no stop or target; an overall stop at ₹6000 of MTM loss.',
      'Exits at 15:15.',
      'On DTE 0 to 6, every weekday.',
      'Strikes are chosen by LTP; a leg that cannot be resolved skips the day.',
      'Slippage unset.',
    ])
  })

  it('says how the entry waits and what is bound to a parameter', () => {
    const declared = [{ ...parameter(), name: 'late', value: '09:30:00' }]
    expect(words({ entry: 'between', entryKind: 'overall_momentum', overallMove: 'points_up', overallMoveRupees: '20' })[0]).toBe(
      'Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY between 09:20 and 09:30, once the combined premium moves up by ₹20.',
    )
    expect(words({ entry: 'between', entryKind: 'condition', expr: 'spot > 25000', to: '=late', parameters: declared })[0]).toBe(
      'Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY between 09:20 and parameter late, when spot > 25000 turns true.',
    )
    expect(words({ entry: 'between', entryKind: 'range_breakout', breakout: { ...straddle().breakout, start: '09:15:00', end: '09:30:00' } })[0]).toMatch(
      /, on a breakout of either end of the 09:15 to 09:30 range\.$/,
    )
    expect(words({ entry: 'between', entryKind: 'momentum' })[0]).toMatch(/, once each leg's momentum is met\.$/)
    expect(words({ parameters: declared }).at(-1)).toBe('Sweeps may vary late.')
  })

  it('says the exits of BTST and positional holds, and the exit conditions', () => {
    expect(words({ holding: 'btst', exitNextDayAt: '09:20:00' })[2]).toBe('Exits the next day at 09:20.')
    expect(words({ holding: 'positional', entryDte: '4', exitDte: '0', exitAt: '15:15:00' })[2]).toBe(
      'Enters at DTE 4 and exits at DTE 0 at 15:15.',
    )
    expect(words({ exits: [{ expr: 'mtm < 0', exit: 'all' }] })[2]).toBe('Exits at 15:15, or when mtm < 0 holds.')
  })

  it('says the overall risk in its units, a target and a hybrid stop', () => {
    expect(
      words({ overallStopKind: 'premium_pct', overallStop: '40', overallTargetKind: 'mtm', overallTarget: '3000', hybridMode: 'cut_loss' })[1],
    ).toBe('A 25% stop on each leg; an overall stop at 40% of the combined premium, an overall target at ₹3000 of MTM profit and a hybrid stop that cuts loss.')
    expect(words({ overallStop: '' })[1]).toBe('A 25% stop on each leg.')
  })

  it('says the filters and the slippage set', () => {
    expect(
      words({ dte: [0], weekdays: ['mon', 'fri'], vixOp: 'above', vixValue: '15', excludedDates: '2026-08-15 2026-01-26', slippage: '0.5' }).slice(3),
    ).toEqual([
      'On DTE 0, on mon and fri, when India VIX is above 15 at the entry, 2 dates left out.',
      'Strikes are chosen by LTP; a leg that cannot be resolved skips the day.',
      'Slippage 0.5% of the premium.',
    ])
    expect(words({ dteEvery: true })[3]).toBe('On every DTE, every weekday.')
    expect(words({ dte: [0, 1], dteMore: '28' })[3]).toBe('On DTE 0, 1 and 28, every weekday.')
  })
})
