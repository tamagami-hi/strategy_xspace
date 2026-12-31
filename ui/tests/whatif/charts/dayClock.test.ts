import { describe, expect, it } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { dayClock, minuteOf, placeIn, tsOf } from '../../../src/whatif/charts/dayClock'
import { OPEN, closeOf } from '../madePicture'

const CANDLES = { first_ts: closeOf(1), last_ts: closeOf(375), seconds: 375, gaps: [], step_seconds: 60 }
const SECONDS = { first_ts: OPEN + 1_000, last_ts: closeOf(375), seconds: 22_500, gaps: [] }

describe("the day's clock of a chart", () => {
  it('has a place for every bar of the day and none after the close, so the paths end at the price scale', () => {
    const clock = dayClock(CANDLES, 60)
    expect([clock.origin, clock.width, clock.last]).toEqual([OPEN, 60, closeOf(374)])
    expect(clock.slots).toEqual(Array.from({ length: 375 }, (_, at) => closeOf(at)))
    expect(dayClock(CANDLES, 300).slots).toHaveLength(75)
  })

  it("reads a bar pointed at as the minute it ends on, and a second as itself", () => {
    expect(minuteOf(chartTime(closeOf(29)), dayClock(CANDLES, 60))).toBe(closeOf(30))
    expect(minuteOf(chartTime(closeOf(30)), dayClock(CANDLES, 300))).toBe(closeOf(35))
    expect(minuteOf(chartTime(OPEN + 7_000), dayClock(SECONDS, 1))).toBe(OPEN + 7_000)
  })

  it('reads no minute after the close', () => {
    const clock = dayClock(CANDLES, 60)
    expect(minuteOf(chartTime(closeOf(374)), clock)).toBe(closeOf(375))
    expect(minuteOf(chartTime(closeOf(375)), clock)).toBeNull()
  })

  it('places a minute on the bar it closes, and between two wider bars by its share', () => {
    expect(placeIn(closeOf(1), dayClock(CANDLES, 60))).toBe(0)
    expect(placeIn(closeOf(30), dayClock(CANDLES, 60))).toBe(29)
    expect(placeIn(closeOf(30), dayClock(CANDLES, 300))).toBe(5)
    expect(placeIn(closeOf(32), dayClock(CANDLES, 300))).toBeCloseTo(5.4, 9)
    expect(placeIn(OPEN + 7_000, dayClock(SECONDS, 1))).toBe(7)
  })

  it('gives back the time of a place, whatever the width of the bars', () => {
    for (const clock of [dayClock(CANDLES, 60), dayClock(CANDLES, 300), dayClock(SECONDS, 1)]) {
      expect(tsOf(placeIn(closeOf(33), clock), clock)).toBeCloseTo(closeOf(33), 3)
    }
  })
})
