import { describe, expect, it } from 'vitest'
import { leftOutLabel } from '../../src/results/leftOutLabel'

describe('the label of what is left out', () => {
  it('gives both causes where a view has both, and none where it has neither', () => {
    const unpriced = '2 positions left out: an exit had no price'
    const across = '1 position left out: held across a split or bonus'
    expect(leftOutLabel({ labels: [unpriced, 'excl. brokerage', across] })).toBe(`${unpriced}; ${across}`)
    expect(leftOutLabel({ labels: [across] })).toBe(across)
    expect(leftOutLabel({ labels: ['excl. brokerage'] })).toBeUndefined()
    expect(leftOutLabel(null)).toBeUndefined()
  })
})
