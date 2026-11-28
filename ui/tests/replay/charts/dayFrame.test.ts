import { describe, expect, it } from 'vitest'
import { originOf } from '../../../src/replay/charts/candles'
import { daySlots } from '../../../src/replay/charts/dayFrame'
import { GRID, at } from '../fixtures'

const ORIGIN = originOf(GRID.first_ts)

describe("the day's frame", () => {
  it('holds every second from the first slot to the day\'s last second on a line of seconds', () => {
    const slots = daySlots(ORIGIN, GRID.last_ts, 1)
    expect([slots.length, slots.at(0), slots.at(1), slots.at(-1)]).toEqual([22_501, at(0), at(1), GRID.last_ts])
  })

  it("ends on the bar that holds the day's last second", () => {
    expect([daySlots(ORIGIN, GRID.last_ts, 60).length, daySlots(ORIGIN, GRID.last_ts, 60).at(-1)]).toEqual([375, at(22_440)])
    expect([daySlots(ORIGIN, GRID.last_ts, 900).length, daySlots(ORIGIN, GRID.last_ts, 900).at(-1)]).toEqual([25, at(21_600)])
    expect(daySlots(ORIGIN, GRID.last_ts + 1000, 900).at(-1)).toBe(at(22_500))
  })
})
