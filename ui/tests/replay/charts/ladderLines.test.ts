import { describe, expect, it } from 'vitest'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { LADDER_LENGTHS, LADDER_TITLE, closesOf, createIndicatorBook, ladderEmaTitle } from '../../../src/replay/charts/indicatorLines'
import { ema } from '../../../src/replay/charts/indicators'

const SECOND = 1_000
const ORIGIN = Date.UTC(2026, 10, 26, 3, 45)
const COUNT = 140
const UNKNOWN = 100
const RUNGS = [8, 13, 21, 34, 55, 89]

function day(unknown: readonly number[] = []): DaySeries {
  const seconds = Array.from({ length: COUNT }, (_, at) => at)
  return {
    ts: seconds.map((each) => ORIGIN + each * SECOND),
    value: seconds.map((each) => (unknown.includes(each) ? null : 200 + Math.round(Math.sin(each / 9) * 800) / 100 + each / 20)),
    strike: null,
  }
}

function sourcesOf(series: DaySeries) {
  return { closes: closesOf([], series, 1, ORIGIN + COUNT * SECOND), vwap: null }
}

function valuesOf(read: ReturnType<ReturnType<typeof createIndicatorBook>['read']>) {
  return Object.fromEntries(read.lines.map((line) => [line.title, line.points.map((point) => point.value)]))
}

function ladderOf(series: DaySeries) {
  return valuesOf(createIndicatorBook().read(['ladder'], sourcesOf(series)))
}

function longestKnown(series: DaySeries, at: number) {
  const known = RUNGS.toReversed().find((length) => ema(series.value, length)[at] !== null)
  return known === undefined ? null : (ema(series.value, known)[at] ?? null)
}

describe('the Fibonacci ladder indicator', () => {
  it('works the six EMAs of 8, 13, 21, 34, 55 and 89 bars, seeded as the chart EMA is', () => {
    expect(LADDER_LENGTHS).toEqual(RUNGS)
    const series = day()
    const lines = ladderOf(series)
    expect(Object.keys(lines)).toEqual([...RUNGS.map(ladderEmaTitle), LADDER_TITLE])
    RUNGS.forEach((length) => expect(lines[ladderEmaTitle(length)]).toEqual(ema(series.value, length)))
  })

  it('follows the longest EMA known at each bar, stepping up as each longer one becomes known', () => {
    const series = day()
    const ladder = ladderOf(series)[LADDER_TITLE]
    expect(ladder.slice(0, 7).every((value) => value === null)).toBe(true)
    RUNGS.forEach((length, rung) => {
      const until = RUNGS[rung + 1] ?? COUNT + 1
      for (let at = length - 1; at < until - 1 && at < COUNT; at += 1) {
        expect(ladder[at], `bar ${at} follows the ${length}-bar EMA`).toBe(ema(series.value, length)[at])
      }
    })
    ladder.forEach((value, at) => expect(value).toBe(longestKnown(series, at)))
  })

  it('leaves the ladder unknown after an unknown bar until the 8-bar EMA is known again', () => {
    const series = day([UNKNOWN])
    const ladder = ladderOf(series)[LADDER_TITLE]
    expect(ladder[UNKNOWN - 1]).toBe(ema(series.value, 89)[UNKNOWN - 1])
    for (let at = UNKNOWN; at < UNKNOWN + 8; at += 1) {
      expect(ladder[at], `bar ${at}`).toBeNull()
    }
    expect(ladder[UNKNOWN + 8]).toBe(ema(series.value, 8)[UNKNOWN + 8])
    expect(ladder[UNKNOWN + 21]).toBe(ema(series.value, 21)[UNKNOWN + 21])
  })

  it('draws the ladder line at the factor set, ×1.00 until one is, the EMAs as they are, and again from the start when the factor changes (UI-18)', () => {
    const series = day()
    const book = createIndicatorBook()
    const plain = book.read(['ladder'], sourcesOf(series))
    const raised = book.read(['ladder'], sourcesOf(series), 1.02)
    expect(raised.restarted).toBe(true)
    expect(raised.generation).toBe(plain.generation + 1)
    const lines = valuesOf(raised)
    RUNGS.forEach((length) => expect(lines[ladderEmaTitle(length)]).toEqual(ema(series.value, length)))
    lines[LADDER_TITLE].forEach((value, at) => {
      const known = longestKnown(series, at)
      expect(value, `bar ${at}`).toBe(known === null ? null : known * 1.02)
    })
    expect(book.read(['ladder'], sourcesOf(series), 1.02).restarted).toBe(false)
  })
})
