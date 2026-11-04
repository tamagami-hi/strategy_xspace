import { describe, expect, it } from 'vitest'
import type { SetupSpec } from '../../../src/api/types/runs'
import { planOf, valuesOf } from '../../../src/pages/sweeps/parameters'
import { PARAMETERS } from './fixtures'

function spec(patch: object): SetupSpec {
  return {
    underlying: { type: 'index', name: 'NIFTY' },
    strategy_type: { type: 'intraday' },
    legs: [],
    parameters: {},
    filters: { dte: null, weekdays: null, vix: null },
    slippage: { pct_of_premium: null },
    ...patch,
  } as SetupSpec
}

describe('the values a parameter takes', () => {
  it('lists declared values as they are', () => {
    expect(valuesOf(PARAMETERS.entry_time)).toEqual({ count: 3, shown: ['09:20:00', '09:30:00', '09:45:00'] })
  })

  it('counts from, to and step up to the last value not above to', () => {
    expect(valuesOf({ value: 1, sweep: { from: 15, to: 42, step: 5 } })).toEqual({
      count: 6,
      shown: ['15', '20', '25', '30', '35', '40'],
    })
  })

  it('computes a step exactly from the decimal text, never through a float', () => {
    expect(valuesOf({ value: 1, sweep: { from: 0.1, to: 0.7, step: 0.2 } }).shown).toEqual(['0.1', '0.3', '0.5', '0.7'])
    expect(valuesOf({ value: 1, sweep: { from: 0.0000001, to: 0.0000003, step: 0.0000001 } }).shown).toEqual([
      '0.0000001',
      '0.0000002',
      '0.0000003',
    ])
    expect(valuesOf({ value: 1, sweep: { from: -0.5, to: 0.5, step: 0.5 } }).shown).toEqual(['-0.5', '0', '0.5'])
  })

  it('is its own value alone with no sweep', () => {
    expect(valuesOf(PARAMETERS.lots)).toEqual({ count: 1, shown: ['1'] })
  })

  it('counts a long range without listing it all', () => {
    const found = valuesOf({ value: 1, sweep: { from: 0, to: 1000000000, step: 1 } })
    expect(found.count).toBe(1000000001)
    expect(found.shown).toHaveLength(20)
  })
})

describe('what a sweep may vary', () => {
  it('lists each declared parameter, fixed when it takes one value, and multiplies the rest', () => {
    const plan = planOf(spec({ parameters: PARAMETERS }))
    expect(plan.parameters.map((each) => [each.name, each.count, each.fixed])).toEqual([
      ['sl_pct', 6, false],
      ['entry_time', 3, false],
      ['lots', 1, true],
    ])
    expect(plan.grid).toBe(18)
    expect(plan.varies).toBe(true)
  })

  it('holds a one-value sweep fixed', () => {
    const plan = planOf(spec({ parameters: { a: { value: 1, sweep: { values: [2] } } } }))
    expect(plan.parameters[0].fixed).toBe(true)
    expect(plan.varies).toBe(false)
  })

  it('offers nothing under the slippage of an intraday strategy, and names what it left out', () => {
    const parameters = { ...PARAMETERS, slip: { value: 0.5, sweep: { values: [0.1, 0.5] } } }
    const plan = planOf(spec({ parameters, slippage: { pct_of_premium: { param: 'slip' } } }))
    expect(plan.parameters.map((each) => each.name)).toEqual(['sl_pct', 'entry_time', 'lots'])
    expect(plan.adjustments).toEqual(['slip'])
    expect(plan.grid).toBe(18)
  })

  it('offers nothing under the filters of an intraday strategy', () => {
    const parameters = { level: { value: 15, sweep: { values: [15, 18] } } }
    const filters = { dte: null, weekdays: null, vix: { op: 'above', value_x100: { param: 'level' }, at: 'entry' } }
    const plan = planOf(spec({ parameters, filters }))
    expect(plan.parameters).toEqual([])
    expect(plan.adjustments).toEqual(['level'])
    expect(plan.varies).toBe(false)
  })

  it('offers them for a BTST strategy, whose filters run inside the test', () => {
    const parameters = { slip: { value: 0.5, sweep: { values: [0.1, 0.5] } } }
    const plan = planOf(
      spec({ parameters, slippage: { pct_of_premium: { param: 'slip' } }, strategy_type: { type: 'btst' } }),
    )
    expect(plan.parameters.map((each) => each.name)).toEqual(['slip'])
    expect(plan.adjustments).toEqual([])
  })
})
