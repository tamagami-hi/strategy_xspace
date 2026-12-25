import { describe, expect, it } from 'vitest'
import { barsScale, monthsOf, weeksOf, wonLine } from '../../../src/results/summary/periods'
import { keyed } from './made'

describe('profit by week and by month', () => {
  it('names a week by its Monday, and gives the days its trades fall on', () => {
    const weeks = weeksOf(keyed({ '2026-W02': -401_651, '2026-W01': 100, '2026-W53': 5 }))
    expect(weeks).toEqual([
      { key: '2026-W01', name: '29 Dec', title: 'Week of 29 December 2025', from: '2025-12-29', to: '2026-01-04', paise: 100 },
      { key: '2026-W02', name: '5 Jan', title: 'Week of 5 January 2026', from: '2026-01-05', to: '2026-01-11', paise: -401_651 },
      { key: '2026-W53', name: '28 Dec', title: 'Week of 28 December 2026', from: '2026-12-28', to: '2027-01-03', paise: 5 },
    ])
  })

  it('gives the week its year too where the run spans two', () => {
    const weeks = weeksOf(keyed({ '2025-W02': 1, '2026-W02': 2 }))
    expect(weeks.map(({ name }) => name)).toEqual(['6 Jan 25', '5 Jan 26'])
  })

  it('names a month by its name, with the year where the run spans two', () => {
    const one = monthsOf(keyed({ '2026-01': 68_141, '2026-02': null }))
    expect(one.map(({ name, title, from, to }) => [name, title, from, to])).toEqual([
      ['Jan', 'January 2026', '2026-01-01', '2026-01-31'],
      ['Feb', 'February 2026', '2026-02-01', '2026-02-28'],
    ])
    const two = monthsOf(keyed({ '2025-12': 1, '2026-01': 2 }))
    expect(two.map(({ name }) => name)).toEqual(['Dec 25', 'Jan 26'])
  })

  it('counts the periods that made money, and names the unknown ones apart', () => {
    const months = monthsOf(keyed({ '2026-01': 5, '2026-02': -5, '2026-03': 0 }))
    expect(wonLine(months, 'months')).toBe('1 of 3 months made money')
    const lacking = monthsOf(keyed({ '2026-01': 5, '2026-02': null }))
    expect(wonLine(lacking, 'months')).toBe('1 of 1 month made money, 1 month is unknown')
  })

  it('has nothing to draw for a metric an older run does not hold', () => {
    expect(weeksOf(undefined)).toEqual([])
    expect(monthsOf({ value: null, n: 0, unit: 'paise' })).toEqual([])
  })
})

describe('the scale of the bars', () => {
  it('takes round steps that hold every bar and the zero line', () => {
    const scale = barsScale([68_141, -1_074_249, 3_724_041])
    expect(scale.ticks).toEqual([-2_000_000, 0, 2_000_000, 4_000_000])
    expect([scale.low, scale.high]).toEqual([-2_000_000, 4_000_000])
  })

  it('starts at zero when nothing lost, and still has height when everything is zero', () => {
    expect(barsScale([10_000, 90_000]).low).toBe(0)
    const flat = barsScale([0, 0])
    expect(flat.high).toBeGreaterThan(flat.low)
  })
})
