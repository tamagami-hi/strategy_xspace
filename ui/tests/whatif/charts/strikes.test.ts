import { describe, expect, it } from 'vitest'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { dayClock } from '../../../src/whatif/charts/dayClock'
import { NO_STRIKES, changesOf, strikesOn } from '../../../src/whatif/charts/strikes'
import { OPEN, closeOf } from '../madePicture'

const CLOCK = dayClock({ first_ts: closeOf(1), last_ts: closeOf(6) }, 60)
const LOW = 2_500_000
const HIGH = 2_505_000

function series(strike: DaySeries['strike'], value = (strike ?? []).map((): number | null => 100)): DaySeries {
  return { ts: value.map((_, at) => closeOf(at + 1)), value, strike, step: 60 }
}

describe('the strike of the real straddle', () => {
  it('is kept for each bar, and a bar whose strike is not that of the bar before it is a change', () => {
    const strikes = strikesOn(NO_STRIKES, series([LOW, LOW, HIGH, HIGH, LOW]), CLOCK, [0, 5])
    expect([...strikes]).toEqual([LOW, LOW, HIGH, HIGH, LOW].map((paise, at) => [closeOf(at), paise]))
    expect(changesOf(strikes)).toEqual([closeOf(2), closeOf(4)])
  })

  it('is the last one of a bar, so one that comes back within the bar is no change', () => {
    const seconds = Array.from({ length: 120 }, (_, at) => at)
    const day = { ts: seconds.map((at) => OPEN + (at + 1) * 1_000), value: seconds.map(() => 100), strike: seconds.map((at) => (at === 70 ? HIGH : LOW)) }
    expect(changesOf(strikesOn(NO_STRIKES, day, CLOCK, [0, 120]))).toEqual([])
    expect(changesOf(strikesOn(NO_STRIKES, { ...day, strike: seconds.map((at) => (at >= 70 ? HIGH : LOW)) }, CLOCK, [0, 120]))).toEqual([closeOf(1)])
  })

  it('leaves out a minute without a price or a strike, and holds the change until the next one that has both', () => {
    const strikes = strikesOn(NO_STRIKES, series([LOW, null, HIGH, HIGH], [100, 100, null, 100]), CLOCK, [0, 4])
    expect(changesOf(strikes)).toEqual([closeOf(3)])
  })

  it('goes on from what is held, and begins again from the first minute', () => {
    const day = series([LOW, LOW, HIGH])
    const held = strikesOn(NO_STRIKES, day, CLOCK, [0, 2])
    expect(changesOf(strikesOn(held, day, CLOCK, [2, 3]))).toEqual([closeOf(2)])
    expect(strikesOn(held, day, CLOCK, [2, 2])).toBe(held)
    expect([...strikesOn(held, day, CLOCK, [0, 1])]).toHaveLength(1)
  })

  it('is nothing where the chart has no strike', () => {
    expect(strikesOn(NO_STRIKES, series(null, [100, 101]), CLOCK, [0, 2])).toBe(NO_STRIKES)
  })
})
