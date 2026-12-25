import { describe, expect, it } from 'vitest'
import { RUPEES, percentOfCapital } from '../../src/charts/curveUnit'

const THREE_LAKH = 30_000_000

describe("the unit a run's profit is drawn in (UI-31)", () => {
  it('leaves paise as they are and reads them in rupees', () => {
    expect(RUPEES.of(-346_903)).toBe(-346_903)
    expect(RUPEES.text(-346_903)).toBe('-₹3,469.03')
  })

  it('takes a percentage of the capital, to two places', () => {
    const percent = percentOfCapital(THREE_LAKH)
    expect(percent.of(3_000_000)).toBe(10)
    expect(percent.text(percent.of(-346_903))).toBe('-1.16%')
    expect(percent.text(percent.of(37_500_000))).toBe('125.00%')
  })

  it('puts no minus sign on a percentage that rounds to nothing', () => {
    const percent = percentOfCapital(THREE_LAKH)
    expect(percent.text(percent.of(-100))).toBe('0.00%')
    expect(percent.text(0)).toBe('0.00%')
  })

  it('steps by the smallest amount its words can tell', () => {
    expect([RUPEES.step, percentOfCapital(THREE_LAKH).step]).toEqual([1, 0.01])
  })
})
