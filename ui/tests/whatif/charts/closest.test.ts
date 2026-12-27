import { describe, expect, it } from 'vitest'
import { closestLines, slotsAfter, slotsOf } from '../../../src/whatif/charts/closest'
import { MINUTE, RANKED, answer, closeOf, rankedAnswer } from '../madePicture'

const paths = (...ids: number[]) => ids.map((path, at) => ({ rank: at + 1, path, average_gap_paise: 100 + at, largest_gap_paise: 200 + at, now_paise: at }))
const TEN = [11, 12, 13, 14, 15, 16, 17, 18, 19, 20]

describe('the colours of the ten closest paths', () => {
  it('stay with a path while it is among the ten, whatever its rank, and one that comes in takes the free one', () => {
    const first = slotsAfter(new Map(), paths(...TEN))
    expect([...first.values()]).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9])
    const next = slotsAfter(first, paths(12, 11, 99, 13, 15, 16, 17, 18, 19, 20))
    expect([12, 11, 99, 13, 20].map((path) => next.get(path))).toEqual([1, 0, 3, 2, 9])
    expect(new Set(next.values()).size).toBe(10)
  })

  it('are the same for every chart and the table, and begin anew with another kept picture', () => {
    const one = { ...RANKED, since_ts: closeOf(20), closest: paths(...TEN) }
    const two = { ...one, closest: paths(...TEN.toReversed()) }
    expect(slotsOf(one).get(20)).toBe(9)
    expect(slotsOf(two).get(20)).toBe(9)
    expect(slotsOf(two)).toBe(slotsOf(two))
    expect(slotsOf({ ...two, since_ts: closeOf(21) }).get(20)).toBe(0)
    expect(slotsOf(one).get(20)).toBe(9)
  })
})

describe('the ten closest paths of a chart', () => {
  it("run from the picture's minute on, in the answer's order, with the prices of the chart's own contract", () => {
    const spot = closestLines(rankedAnswer(), { kind: 'spot' })
    expect(spot.map(({ rank, path }) => [rank, path])).toEqual(RANKED.closest.map(({ rank, path }) => [rank, path]))
    expect(spot[2]).toMatchObject({ minutes: [0, 1, 2].map((at) => closeOf(3) + at * MINUTE), levels: [100.1, 100.2, 101.4] })
    const put = closestLines(rankedAnswer(), { kind: 'pe', strike: 2_500_000 })
    expect(put.map(({ path, slot }) => [path, slot])).toEqual(spot.map(({ path, slot }) => [path, slot]))
    expect(put[2].levels[2]).toBe(50.7)
  })

  it('are none before the first fifteen minutes, without a ranking, and on a chart that has none', () => {
    expect(closestLines(rankedAnswer({ closest: [], close_paths: null, missing: { closest: 'too_early' } }), { kind: 'spot' })).toEqual([])
    expect(closestLines(answer(), { kind: 'spot' })).toEqual([])
    expect(closestLines(rankedAnswer(), { kind: 'atm_iv' })).toEqual([])
    expect(closestLines(rankedAnswer(), { kind: 'vix' })).toEqual([])
  })
})
