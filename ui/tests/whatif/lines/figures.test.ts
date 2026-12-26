import { describe, expect, it } from 'vitest'
import { lineFigures } from '../../../src/whatif/lines/figures'

const TEN = Date.UTC(2021, 1, 1, 4, 30)
const MINUTE = 60_000

function series(values: readonly (number | null)[], step = MINUTE) {
  return { ts: values.map((_, at) => TEN + at * step), value: values }
}

function at(minute: number) {
  return TEN + minute * MINUTE
}

describe('the figures of the real day, by the minutes closes', () => {
  it('works out the close, the change, the ends with their minutes and the largest hour', () => {
    expect(lineFigures(series([200, 190, 210, 206]), series([5, 9, 7, 4]), at(0), at(3))).toEqual({
      start_paise: 20_000,
      close_paise: 20_600,
      change_percent: 3,
      lowest: { paise: 19_000, ts: at(1) },
      highest: { paise: 21_000, ts: at(2) },
      largest_within_an_hour_paise: 2000,
      straddle: {
        start_paise: 500,
        close_paise: 400,
        lowest: { paise: 400, ts: at(3) },
        highest: { paise: 900, ts: at(1) },
      },
    })
  })

  it('reads nothing before the first minute or after the last', () => {
    const { close_paise, lowest, highest } = lineFigures(series([1, 200, 190, 999]), null, at(1), at(2))
    expect([close_paise, lowest, highest]).toEqual([19_000, { paise: 19_000, ts: at(2) }, { paise: 20_000, ts: at(1) }])
  })

  it('finds the largest move among minutes at most an hour apart, with its sign', () => {
    const slow = Array.from({ length: 122 }, (_, minute) => 1000 - minute)
    expect(lineFigures(series(slow), null, at(0), at(121)).largest_within_an_hour_paise).toBe(-6000)
  })

  it('takes a second-by-second day at the end of each minute', () => {
    const seconds = Array.from({ length: 121 }, (_, second) => (second % 60 === 0 ? 100 + second / 60 : 500))
    const figures = lineFigures(series(seconds, 1000), null, at(0), at(2))
    expect([figures.close_paise, figures.highest]).toEqual([10_200, { paise: 10_200, ts: at(2) }])
  })

  it('leaves unknown what a missing minute leaves unknown, and never writes 0', () => {
    const figures = lineFigures(series([null, 190, 210, null]), null, at(0), at(3))
    expect(figures).toEqual({
      start_paise: null,
      close_paise: null,
      change_percent: null,
      lowest: { paise: 19_000, ts: at(1) },
      highest: { paise: 21_000, ts: at(2) },
      largest_within_an_hour_paise: 2000,
      straddle: null,
    })
    expect(lineFigures(series([]), null, at(0), at(3))).toMatchObject({
      lowest: { paise: null, ts: null },
      largest_within_an_hour_paise: null,
    })
  })

  it('does not carry the last price of an older minute into a minute without one', () => {
    const gap = { ts: [at(0), at(1), at(3)], value: [100, 110, 120] }
    expect(lineFigures(gap, null, at(0), at(2)).close_paise).toBeNull()
  })
})
