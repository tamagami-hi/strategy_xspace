import { describe, expect, it } from 'vitest'
import { monthOf, monthTitle, shiftMonth, weeksOf } from '../../src/format/months'

describe('the months a calendar steps through', () => {
  it('steps from December into January and from January back into December', () => {
    expect(shiftMonth('2026-12', 1)).toBe('2027-01')
    expect(shiftMonth('2027-01', -1)).toBe('2026-12')
    expect(shiftMonth('2026-10', 14)).toBe('2027-12')
  })

  it('names a month in words and finds the month of a date', () => {
    expect(monthTitle('2027-01')).toBe('January 2027')
    expect(monthOf('2026-10-19')).toBe('2026-10')
  })

  it('opens a month that begins on a Sunday with six blank days, in six rows', () => {
    const weeks = weeksOf('2026-11')
    expect(weeks[0]).toEqual([null, null, null, null, null, null, '2026-11-01'])
    expect(weeks).toHaveLength(6)
    expect(weeks[5]).toEqual(['2026-11-30'])
  })

  it('gives a month that begins on a Saturday six rows, its last day alone in the sixth', () => {
    const weeks = weeksOf('2026-08')
    expect(weeks[0]).toEqual([null, null, null, null, null, '2026-08-01', '2026-08-02'])
    expect(weeks).toHaveLength(6)
    expect(weeks[5]).toEqual(['2026-08-31'])
  })

  it('fits a February of 28 days that begins on a Monday into four whole weeks', () => {
    const weeks = weeksOf('2027-02')
    expect(weeks).toHaveLength(4)
    expect(weeks[0][0]).toBe('2027-02-01')
    expect(weeks[3]).toHaveLength(7)
    expect(weeks[3][6]).toBe('2027-02-28')
  })
})
