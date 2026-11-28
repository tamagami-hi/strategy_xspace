import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import type { SeriesReply } from '../../../src/api/types/replay'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { type VolumeSeries, createMinuteTally, marketVolumes, sessionOpen } from '../../../src/replay/charts/minuteVwap'

const FIXTURE = join(process.cwd(), '../tests/fixtures/vwap/minute_vwap.json')
const SECOND_MS = 1000
const MINUTE_MS = 60_000

interface Case {
  name: string
  open: number
  readings: { second: number; price: number | null; legs: string[]; volumes: Record<string, number> }[]
  vwap: { second: number; paise: number | null }[]
}

interface OneLeg {
  test: Case
  prices: DaySeries
  volumes: VolumeSeries
}

const CASES = (JSON.parse(readFileSync(FIXTURE, 'utf8')) as { cases: Case[] }).cases

function oneLeg(test: Case): OneLeg[] {
  if (!test.readings.every((reading) => reading.legs.length === 1)) {
    return []
  }
  const ts = test.readings.map((reading) => reading.second * SECOND_MS)
  return [
    {
      test,
      prices: { ts, value: test.readings.map((reading) => reading.price), strike: null },
      volumes: { ts, volume: test.readings.map(({ legs, volumes }) => volumes[legs[0]] ?? null) },
    },
  ]
}

function expectVwap(found: number | null, expected: number | null, what: string) {
  if (found === null || expected === null) {
    expect(found, what).toBe(expected)
  } else {
    expect(found, what).toBeCloseTo(expected, 9)
  }
}

const SINGLE = CASES.flatMap(oneLeg)

function cut(series: DaySeries, volumes: VolumeSeries, clock: number): [DaySeries, VolumeSeries] {
  const kept = series.ts.filter((ts) => ts <= clock).length
  return [
    { ...series, ts: series.ts.slice(0, kept), value: series.value.slice(0, kept) },
    { ts: volumes.ts.slice(0, kept), volume: volumes.volume.slice(0, kept) },
  ]
}

describe("Spike's minute VWAP of one instrument, as ssp-core's", () => {
  it('reads the shared fixture and gives every one-leg case its stamps', () => {
    expect(SINGLE.length).toBeGreaterThanOrEqual(6)
    for (const { test, prices, volumes } of SINGLE) {
      const read = createMinuteTally().read(prices, volumes, test.open * SECOND_MS, Number.POSITIVE_INFINITY)
      for (const { second, paise } of test.vwap) {
        expectVwap(read.vwapBy(second * SECOND_MS), paise, `${test.name} at ${second}`)
      }
    }
  })

  it("gives Spike's worked example, 104 at 10 and 106 at 20, as 105.3333", () => {
    const worked = SINGLE.find(({ test }) => test.name.startsWith('one instrument'))
    if (worked === undefined) {
      throw new Error('the one-instrument example is in the fixture')
    }
    const read = createMinuteTally().read(worked.prices, worked.volumes, worked.test.open * SECOND_MS, Number.POSITIVE_INFINITY)
    expect((read.vwapBy(33_480 * SECOND_MS) ?? 0) / 100).toBeCloseTo(105.333_333_333, 6)
  })

  it('steps with the clock to the stamps of the day read only so far, and starts again on a seek back', () => {
    for (const { test, prices, volumes } of SINGLE) {
      const open = test.open * SECOND_MS
      const tally = createMinuteTally()
      const last = (prices.ts.at(-1) ?? 0) + 2 * MINUTE_MS
      for (let clock = open - MINUTE_MS; clock <= last; clock += 7 * SECOND_MS) {
        const stepped = tally.read(prices, volumes, open, clock).vwapBy(clock)
        const [seenPrices, seenVolumes] = cut(prices, volumes, clock)
        const fresh = createMinuteTally().read(seenPrices, seenVolumes, open, clock).vwapBy(clock)
        expectVwap(stepped, fresh, `${test.name} at ${clock}`)
        const expected = test.vwap.filter(({ second }) => second * SECOND_MS <= clock).at(-1)
        if (expected !== undefined && Math.floor((expected.second * SECOND_MS) / MINUTE_MS) === Math.floor(clock / MINUTE_MS)) {
          expectVwap(stepped, expected.paise, `${test.name} worked at ${clock}`)
        }
      }
      const back = tally.read(prices, volumes, open, open + MINUTE_MS).vwapBy(open + MINUTE_MS)
      const [seenPrices, seenVolumes] = cut(prices, volumes, open + MINUTE_MS)
      expectVwap(back, createMinuteTally().read(seenPrices, seenVolumes, open, open + MINUTE_MS).vwapBy(open + MINUTE_MS), `${test.name} after a seek back`)
    }
  })

  it("opens at 09:15 IST on the replay's date, as the engine's bars do", () => {
    expect(sessionOpen('2026-11-27')).toBe(Date.UTC(2026, 10, 27, 3, 45))
  })

  it("keeps each second's last volume reading", () => {
    const reply: SeriesReply = { rows: [{ ts: 1_000, volume: 5 }, { ts: 1_400, volume: 7 }, { ts: 2_100, volume: null }], gaps: [] }
    expect(marketVolumes(reply)).toEqual({ ts: [1_000, 2_000], volume: [7, null] })
  })
})
