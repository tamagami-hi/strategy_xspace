import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { bollinger, ema, rsi, vwap } from '../../../src/replay/charts/indicators'

const FIXTURES = join(process.cwd(), '../tests/fixtures/indicators')
const TOLERANCE = 1e-9

function rows(name: string): string[][] {
  const [, ...lines] = readFileSync(join(FIXTURES, name), 'utf8').trim().split('\n')
  return lines.map((line) => line.split(','))
}

function numberOf(text: string) {
  return text === 'nan' ? null : Number(text)
}

const BARS = rows('bars.csv').map(([, open, high, low, close, volume]) => ({
  open: Number(open),
  high: Number(high),
  low: Number(low),
  close: Number(close),
  volume: Number(volume),
}))
const CLOSES = BARS.map((bar) => bar.close)

function expectClose(found: readonly (number | null)[], expected: readonly (number | null)[]) {
  expect(found).toHaveLength(expected.length)
  found.forEach((value, at) => {
    const want = expected[at]
    if (want === null) {
      expect(value, `sample ${at} is not known yet`).toBeNull()
      return
    }
    expect(value, `sample ${at}`).not.toBeNull()
    expect(Math.abs((value ?? 0) - want), `sample ${at}`).toBeLessThanOrEqual(TOLERANCE * Math.max(Math.abs(want), 1))
  })
}

describe("a chart's indicators, by the strategy spec's definitions", () => {
  it.each([5, 20])('ema(%i) is seeded with the mean of its first samples and equals TA-Lib', (n) => {
    expectClose(ema(CLOSES, n), rows(`ema_${n}.csv`).map(([value]) => numberOf(value)))
  })

  it.each([5, 14])("rsi(%i) is Wilder's and equals TA-Lib", (n) => {
    expectClose(rsi(CLOSES, n), rows(`rsi_${n}.csv`).map(([value]) => numberOf(value)))
  })

  it.each([
    [20, 2],
    [5, 1.5],
  ])('bollinger(%i, %d) takes the population deviation and equals TA-Lib', (n, k) => {
    const expected = rows(`bollinger_${n}_${k.toFixed(1)}.csv`)
    const bands = bollinger(CLOSES, n, k)
    expectClose(
      bands.map((band) => band?.mid ?? null),
      expected.map(([mid]) => numberOf(mid)),
    )
    expectClose(
      bands.map((band) => band?.upper ?? null),
      expected.map(([, upper]) => numberOf(upper)),
    )
    expectClose(
      bands.map((band) => band?.lower ?? null),
      expected.map(([, , lower]) => numberOf(lower)),
    )
  })

  it('an ema seeds again after an unknown value instead of bridging it, as the builder does', () => {
    expect(ema([10, 20, null, 30, 50, 80], 2)).toEqual([null, 15, null, null, 40, (2 / 3) * 80 + 40 / 3])
  })

  it('rsi needs its changes again after an unknown value', () => {
    expect(rsi([10, 20, null, 30, 50], 1)).toEqual([null, 100, null, null, 100])
  })

  it('the bands are unknown until an unknown value has left their window', () => {
    expect(bollinger([1, 2, null, 3, 4], 2, 2).map((band) => band?.mid ?? null)).toEqual([null, 1.5, null, null, 3.5])
  })

  it('rsi is 100 when nothing fell, and 50 when nothing moved', () => {
    expect(rsi([1, 2, 3, 4], 2).slice(2)).toEqual([100, 100])
    expect(rsi([5, 5, 5, 5], 2).slice(2)).toEqual([50, 50])
  })

  it('vwap weighs each bar by its typical price and volume from the first bar, worked by hand', () => {
    const bars = [
      { high: 12, low: 9, close: 9, volume: 100 },
      { high: 15, low: 12, close: 12, volume: 300 },
      { high: 12, low: 12, close: 12, volume: 0 },
    ]
    const first = (12 + 9 + 9) / 3
    const second = (15 + 12 + 12) / 3
    expectClose(vwap(bars), [first, (first * 100 + second * 300) / 400, (first * 100 + second * 300) / 400])
  })

  it('vwap starts again on a bar that says so, after an unknown volume too', () => {
    const bars = [
      { high: 10, low: 10, close: 10, volume: 100 },
      { high: 12, low: 12, close: 12, volume: null },
      { high: 20, low: 20, close: 20, volume: 50, restart: true },
      { high: 26, low: 26, close: 26, volume: 50 },
    ]
    expect(vwap(bars)).toEqual([10, null, 20, 23])
  })

  it('vwap is unknown before a trade and from a bar with unknown volume to the end of the day', () => {
    const bars = [
      { high: 10, low: 10, close: 10, volume: 0 },
      { high: 11, low: 11, close: 11, volume: 50 },
      { high: 12, low: 12, close: 12, volume: null },
      { high: 13, low: 13, close: 13, volume: 50 },
    ]
    expect(vwap(bars)).toEqual([null, 11, null, null])
  })
})
