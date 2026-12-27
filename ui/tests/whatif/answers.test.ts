import { describe, expect, it } from 'vitest'
import { CHAIN, PICTURE, READING, SETTING } from './answers'

function sum(values: readonly number[]) {
  return values.reduce((total, each) => total + each, 0)
}

describe('the invented answers agree with each other', () => {
  it('has one value for each minute from the picture to the close, in every list of it', () => {
    const minutes = (PICTURE.closes_ts - PICTURE.minute_ts) / PICTURE.step_ms + 1
    expect(PICTURE.minutes).toBe(minutes)
    for (const { of, edges, middle, lines, grid } of PICTURE.charts) {
      const lists = [edges.lower, edges.upper, middle, grid?.counts ?? [], grid?.beyond ?? [], ...lines.flatMap((line) => line?.values ? [line.values] : [])]
      expect([of, ...new Set(lists.map((each) => each.length))]).toEqual([of, minutes])
    }
    expect(READING.time?.if_nothing_moves).toHaveLength(minutes)
  })

  it('counts every path at every minute once', () => {
    for (const { grid, without_a_price: unpriced } of PICTURE.charts) {
      const counted = grid?.counts.map((row, at) => sum(row) + sum(grid.beyond[at]))
      expect(new Set(counted)).toEqual(new Set([PICTURE.paths - unpriced]))
    }
  })

  it('tells one price of the contract in the chain and in the reading, and its parts add up', () => {
    const there = CHAIN.strikes.find((each) => each.strike_paise === SETTING.strikes.at_the_money_paise)?.pe
    const { from_paise: from, to_paise: to, by_the_minute: byTheMinute, ...parts } = READING.why ?? { from_paise: null, to_paise: null, by_the_minute: null }
    expect([from, to]).toEqual([there?.at_the_start_paise, there?.price_paise])
    expect(sum(Object.values(parts).map(Number))).toBe(Number(to) - Number(from))
    const last = Object.entries(byTheMinute ?? {}).map(([force, values]) => [force, values.at(-1)])
    expect({ ...Object.fromEntries(last), left_over_paise: 0 }).toEqual(parts)
  })
})
