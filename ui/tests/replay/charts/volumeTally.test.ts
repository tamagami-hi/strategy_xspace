import { describe, expect, it } from 'vitest'
import { type BarVolumes, type VolumeSeries, bucketVolumes, createVolumeTally } from '../../../src/replay/charts/barVolume'

const SECOND = 1_000
const ORIGIN = Date.UTC(2026, 10, 25, 3, 45)
const WIDTHS = [1, 60, 300]
const FELL_AT = 70
const LOST_AT = 130
const QUIET_FROM = 150
const QUIET_TO = 185
const K1 = 2_500_000
const K2 = 2_505_000

function at(seconds: number) {
  return ORIGIN + seconds * SECOND
}

function cumulative(seconds: number, rate: number) {
  if (seconds === LOST_AT) {
    return null
  }
  return 100 + rate * (seconds === FELL_AT ? seconds - 10 : seconds)
}

function day(rate = 7): VolumeSeries {
  const seconds = Array.from({ length: 204 }, (_, step) => step - 3).filter((each) => each < QUIET_FROM || each > QUIET_TO)
  return { ts: seconds.map(at), volume: seconds.map((each) => cumulative(each, rate)) }
}

function rolling(rollAt: number): VolumeSeries {
  const seconds = Array.from({ length: 134 }, (_, step) => step - 3)
  return {
    ts: seconds.map(at),
    volume: seconds.map((each) => (each < rollAt ? 100 + 7 * each : 5_000 + 3 * each)),
    strike: seconds.map((each) => (each < rollAt ? K1 : K2)),
  }
}

function counted(series: VolumeSeries) {
  let reads = 0
  const watched = <T,>(values: readonly T[]) =>
    new Proxy(values, {
      get(target, key, receiver) {
        if (typeof key === 'string' && /^\d+$/.test(key)) {
          reads += 1
        }
        return Reflect.get(target, key, receiver)
      },
    })
  return { series: { ts: watched(series.ts), volume: watched(series.volume) }, reads: () => reads }
}

function expectSame({ volumeAt }: BarVolumes, whole: ReadonlyMap<number, number | null>) {
  expect([...whole.keys()].map(volumeAt)).toEqual([...whole.values()])
  expect(volumeAt(at(-1_000))).toBeNull()
}

describe("a pane's volume tally, stepped forward with the replay clock", () => {
  it.each(WIDTHS)('gives every bar the volume a whole-day bucketing gives, at each tick, %i-second bars', (width) => {
    for (const series of [day(), rolling(71)]) {
      const tally = createVolumeTally()
      for (let seconds = -4; seconds <= 201; seconds += 1) {
        expectSame(tally.read(series, ORIGIN, width, at(seconds)), bucketVolumes(series, ORIGIN, width, at(seconds)))
      }
    }
  })

  it("starts a bar's volume afresh from the reading where the strike changes, and marks that bar", () => {
    const bars = createVolumeTally().read(rolling(71), ORIGIN, 60, at(130))
    expect([ORIGIN, at(60), at(120)].map(bars.volumeAt)).toEqual([7 * 60, 3 * (120 - 71), 3 * 10])
    expect([ORIGIN, at(60), at(120)].map(bars.rolledAt)).toEqual([false, true, false])
  })

  it("starts afresh where the strike changes at a bar's first reading too, and never marks a series with no strike", () => {
    const bars = createVolumeTally().read(rolling(121), ORIGIN, 60, at(130))
    expect([at(60), at(120)].map(bars.volumeAt)).toEqual([7 * 60, 3 * 9])
    expect([at(60), at(120)].map(bars.rolledAt)).toEqual([false, true])
    const plain = createVolumeTally().read(day(), ORIGIN, 60, at(200))
    expect([ORIGIN, at(60), at(120), at(180)].some(plain.rolledAt)).toBe(false)
  })

  it.each(WIDTHS)('keeps up when the clock jumps forward unevenly, %i-second bars', (width) => {
    const series = day()
    const tally = createVolumeTally()
    for (const seconds of [-2, 0, 1, 18, 19, 79, 80, 131, 190, 201]) {
      expectSame(tally.read(series, ORIGIN, width, at(seconds)), bucketVolumes(series, ORIGIN, width, at(seconds)))
    }
  })

  it('reads only the readings after the last tick', () => {
    const watched = counted(day())
    const tally = createVolumeTally()
    tally.read(watched.series, ORIGIN, 60, at(100))
    const before = watched.reads()
    tally.read(watched.series, ORIGIN, 60, at(103))
    expect(watched.reads() - before).toBeLessThanOrEqual(10)
  })

  it('starts again for another volume series, another width or an earlier clock', () => {
    const first = day()
    const second = day(5)
    const tally = createVolumeTally()
    tally.read(first, ORIGIN, 60, at(100))
    expectSame(tally.read(second, ORIGIN, 60, at(100)), bucketVolumes(second, ORIGIN, 60, at(100)))
    expectSame(tally.read(second, ORIGIN, 300, at(100)), bucketVolumes(second, ORIGIN, 300, at(100)))
    expectSame(tally.read(second, ORIGIN, 300, at(40)), bucketVolumes(second, ORIGIN, 300, at(40)))
  })
})
