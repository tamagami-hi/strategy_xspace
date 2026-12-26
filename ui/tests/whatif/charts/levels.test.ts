import { describe, expect, it } from 'vitest'
import { dayClock } from '../../../src/whatif/charts/dayClock'
import { type NamedLevel, closesSoFar, drawnLevels, realDay } from '../../../src/whatif/charts/levels'
import { MINUTE, OPEN, closeOf } from '../madePicture'

const CLOCK = dayClock({ first_ts: closeOf(1), last_ts: closeOf(5) }, 60)
const PEAK: NamedLevel = { id: 'peak', words: 'Peak 10:26', look: 'peak', paise: 9_320, from: closeOf(2) }
const PIVOT: NamedLevel = { id: 'R1', words: 'R1', look: 'pivot', paise: 10_250 }
const STILL: NamedLevel = { id: 'still', words: 'If nothing moves', look: 'still', paise: [6_460, null, 6_445] }

describe('the named levels of a chart', () => {
  it('run across the day, or from their own minute on, when they are one number', () => {
    expect(drawnLevels([PEAK, PIVOT], { kind: 'spot' }, closeOf(3), CLOCK)).toEqual([
      { words: 'Peak 10:26', look: 'peak', minutes: [closeOf(2), closeOf(5)], levels: [93.2, 93.2], across: true },
      { words: 'R1', look: 'pivot', minutes: [OPEN, closeOf(5)], levels: [102.5, 102.5], across: true },
    ])
  })

  it("run a minute at a time from the picture's own when they are a list, an unknown one a gap, and wait for a picture", () => {
    expect(drawnLevels([STILL], { kind: 'pe', strike: 1 }, closeOf(3), CLOCK)).toEqual([
      { words: 'If nothing moves', look: 'still', minutes: [3, 4, 5].map(closeOf), levels: [64.6, null, 64.45], across: false },
    ])
    expect(drawnLevels([STILL, PIVOT], { kind: 'spot' }, null, CLOCK).map(({ words }) => words)).toEqual(['R1'])
  })

  it("are read in the chart's own unit", () => {
    expect(drawnLevels([{ ...PIVOT, paise: 128_000 }], { kind: 'atm_iv' }, null, CLOCK)[0].levels).toEqual([12.8, 12.8])
  })
})

describe('the rest of the real day', () => {
  it('is its level at the end of each minute after the replay, unknown where the minute holds none', () => {
    const ts = [1, 2, 3, 5].map(closeOf)
    expect(realDay({ ts, value: [101, 102, 103, 105] }, closeOf(2), CLOCK)).toEqual({ minutes: [2, 3, 4, 5].map(closeOf), levels: [102, 103, null, 105] })
  })

  it('is read by the minute on a per-second day, beginning at the second the replay stands on', () => {
    const ts = Array.from({ length: 300 }, (_, at) => OPEN + (at + 1) * 1_000)
    const rest = realDay({ ts, value: ts.map((_, at) => at + 1) }, closeOf(3) + 7_000, dayClock({ first_ts: OPEN + 1_000, last_ts: closeOf(5) }, 1))
    expect(rest).toEqual({ minutes: [closeOf(3) + 7_000, closeOf(4), closeOf(5)], levels: [187, 240, 300] })
    expect(rest.minutes[1] - closeOf(3)).toBe(MINUTE)
  })
})

describe('the closes of the market so far', () => {
  it('are its level at the end of each minute, unknown where the minute holds none, up to the replay and never past it', () => {
    const ts = [1, 2, 4, 5].map(closeOf)
    expect(closesSoFar({ ts, value: [101, 102, 104, 105] }, closeOf(4), CLOCK)).toEqual({ minutes: [1, 2, 3, 4].map(closeOf), levels: [101, 102, null, 104] })
  })

  it('end at the second the replay stands on, inside a minute', () => {
    const ts = Array.from({ length: 300 }, (_, at) => OPEN + (at + 1) * 1_000)
    const day = dayClock({ first_ts: OPEN + 1_000, last_ts: closeOf(5) }, 60)
    expect(closesSoFar({ ts, value: ts.map((_, at) => at + 1) }, closeOf(2) + 7_000, day)).toEqual({ minutes: [closeOf(1), closeOf(2), closeOf(2) + 7_000], levels: [60, 120, 127] })
    expect(closesSoFar({ ts, value: ts.map((_, at) => at + 1) }, OPEN - MINUTE, day)).toEqual({ minutes: [], levels: [] })
  })
})
