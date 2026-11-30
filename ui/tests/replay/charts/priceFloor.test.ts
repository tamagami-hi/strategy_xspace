import { describe, expect, it } from 'vitest'
import { floorOf, floored } from '../../../src/replay/charts/priceFloor'

describe("a chart's least price span", () => {
  it('widens a range narrower than its floor about its middle, and keeps a wider one', () => {
    const narrow = { priceRange: { minValue: 24_956, maxValue: 24_992 } }
    const widened = floored(narrow, 0.005)
    expect(widened?.priceRange?.minValue).toBeCloseTo(24_974 - 62.435, 6)
    expect(widened?.priceRange?.maxValue).toBeCloseTo(24_974 + 62.435, 6)
    const wide = { priceRange: { minValue: 24_800, maxValue: 25_100 } }
    expect(floored(wide, 0.005)).toBe(wide)
    expect(floored(null, 0.005)).toBeNull()
    expect(floored(narrow, null)).toBe(narrow)
  })

  it('is a share of the price for a market chart and none for Strategy MTM or a condition', () => {
    expect(floorOf({ kind: 'spot' })).toBe(0.005)
    expect(floorOf({ kind: 'ce', strike: 2_500_000 })).toBe(0.1)
    expect(floorOf({ kind: 'strategy_mtm' })).toBeNull()
    expect(floorOf({ kind: 'condition', key: 'exit:0:0', label: 'Exit 1' })).toBeNull()
  })
})
