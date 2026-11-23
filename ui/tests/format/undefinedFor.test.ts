import { describe, expect, it } from 'vitest'
import { undefinedWhy } from '../../src/format/causes'
import { UNDEFINED_FOR } from '../../src/format/undefinedFor'
import { EDGE, HEADLINE, PERFORMANCE, RISK } from '../../src/results/categories'

const ALWAYS_HAS_A_VALUE = new Set(['trades', 'days_traded', 'days_kept', 'longest_drawdown', 'family_trials', 'slippage_pct', 'charges_by_component'])
const BROKERAGE = { part: 'brokerage', fills: 4, trades: 2, days: 2, first_day: '2026-10-19', last_day: '2026-10-20' }
const CAUSE = { causes: [BROKERAGE], metrics: { gain_to_pain: [0] } } as never
const NONE = { causes: [], metrics: {} } as never

function metric(value: number | null, needs?: string) {
  return { value, n: 57, unit: 'number', ...(needs === undefined ? {} : { needs }) } as never
}

describe('why a figure is undefined', () => {
  it('is written for every tile that can have no value', () => {
    const sections = [...PERFORMANCE, ...RISK]
    const keys = [...HEADLINE, ...EDGE, ...sections.flatMap((section) => section.lines)].map(([key]) => key)
    expect(keys.filter((key) => !ALWAYS_HAS_A_VALUE.has(key) && UNDEFINED_FOR[key] === undefined)).toEqual([])
  })

  it('is said of a figure with no value, no cause and nothing it needs', () => {
    expect(undefinedWhy('gain_to_pain', metric(null), NONE)).toBe('no losing month to divide by')
  })

  it('is not said of a known figure, one that needs something, one with a cause, or before the causes are read', () => {
    expect(undefinedWhy('gain_to_pain', metric(3), NONE)).toBeNull()
    expect(undefinedWhy('sharpe', metric(null, 'capital'), NONE)).toBeNull()
    expect(undefinedWhy('gain_to_pain', metric(null), CAUSE)).toBeNull()
    expect(undefinedWhy('gain_to_pain', metric(null), undefined)).toBeNull()
    expect(undefinedWhy('some_later_figure', metric(null), NONE)).toBeNull()
  })
})
