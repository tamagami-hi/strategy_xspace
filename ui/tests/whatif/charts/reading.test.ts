import { describe, expect, it } from 'vitest'
import type { Candle } from '../../../src/replay/charts/candles'
import { dayClock } from '../../../src/whatif/charts/dayClock'
import { type Drawing, drawingOf } from '../../../src/whatif/charts/picture'
import { type RealPrice, priceAt, toldAt as toldKept } from '../../../src/whatif/charts/reading'
import { NO_STRIKES } from '../../../src/whatif/charts/strikes'
import { OPEN, SPOT_ANSWER, answer, closeOf, lineOf, spotWith } from '../madePicture'

const CLOCK = dayClock({ first_ts: closeOf(1), last_ts: closeOf(5) }, 60)
const DRAWING = drawingOf(answer(), { kind: 'spot' }) as Drawing

const toldAt = (...asked: Parameters<typeof toldKept>) => {
  const told = toldKept(...asked)
  return { ...told, paths: told.paths.replaceAll('\u00a0', ' ') }
}

function candle(minute: number, close: number): Candle {
  return { start: closeOf(minute - 1), open: close - 1, high: close + 2, low: close - 2, close, seconds: 60 }
}

const REAL: RealPrice = { candles: [candle(1, 24_400), candle(3, 24_431.2)], strikes: NO_STRIKES, position: closeOf(3), bars: true }

describe('the reading of a chart', () => {
  it('is the newest bar while nothing is pointed at', () => {
    expect(toldAt(null, CLOCK, REAL, DRAWING)).toEqual({ when: '09:18', real: 'O 24,430.20  H 24,433.20  L 24,429.20  C 24,431.20', paths: '' })
    expect(toldAt(null, CLOCK, { ...REAL, bars: false }, DRAWING).real).toBe('24,431.20')
    expect(toldAt(null, CLOCK, { ...REAL, candles: [] }, null)).toEqual({ when: '', real: 'no price yet', paths: '' })
  })

  it('is the bar of a past minute with the edges as drawn an hour before it, and says where the bar is missing', () => {
    expect(toldAt(closeOf(1), CLOCK, REAL, DRAWING)).toEqual({ when: '09:16', real: 'O 24,399.00  H 24,402.00  L 24,398.00  C 24,400.00', paths: '' })
    expect(toldAt(closeOf(2), CLOCK, REAL, DRAWING)).toEqual({ when: '09:17', real: 'no price', paths: 'Edges as drawn an hour before 98.50 to 101.50' })
    expect(toldAt(closeOf(2), CLOCK, REAL, null).paths).toBe('')
  })

  it('is the edges, the middle and every line at a minute still to come, from the highest down', () => {
    expect(toldAt(closeOf(5), CLOCK, REAL, DRAWING)).toEqual({
      when: '09:20',
      real: '',
      paths: 'Edges 97.00 to 103.00  90 of 100 paths 97.80 to 102.20  Half of the paths 99.10 to 100.80  Middle 100.20  Upper extreme 103.10  Normal 100.30  Lower extreme 97.20',
    })
    expect(toldAt(closeOf(5), CLOCK, REAL, null)).toEqual({ when: '09:20', real: '', paths: '' })
  })

  it('is the bar of a minute still to come beside the paths where the whole real day is shown, and the bar of the replay while nothing is pointed at', () => {
    const whole = { ...REAL, candles: [...REAL.candles, candle(5, 24_440)] }
    expect(toldAt(closeOf(5), CLOCK, whole, DRAWING)).toMatchObject({ real: 'O 24,439.00  H 24,442.00  L 24,438.00  C 24,440.00', paths: 'Edges 97.00 to 103.00  90 of 100 paths 97.80 to 102.20  Half of the paths 99.10 to 100.80  Middle 100.20  Upper extreme 103.10  Normal 100.30  Lower extreme 97.20' })
    expect(toldAt(null, CLOCK, whole, DRAWING)).toMatchObject({ when: '09:18', real: 'O 24,430.20  H 24,433.20  L 24,429.20  C 24,431.20' })
  })

  it('adds the lines beside the paths that are named to it, from their own first minute on, and reads them alone where there is no picture', () => {
    const second = { words: 'Closest 2', minutes: [3, 4, 5].map(closeOf), levels: [100, null, 104] }
    expect(toldAt(closeOf(5), CLOCK, REAL, DRAWING, [second]).paths).toMatch(/Lower extreme 97.20  Closest 2 104.00$/)
    expect(toldAt(closeOf(4), CLOCK, REAL, null, [second]).paths).toBe('Closest 2 unknown')
    expect(toldAt(closeOf(2), CLOCK, REAL, null, [second]).paths).toBe('')
  })

  it('says unknown for an unknown level, never 0, and nothing of a line that trading has halted', () => {
    const lines = [lineOf('lower', 10_000, null, null), ...SPOT_ANSWER.lines.slice(1)]
    const drawing = drawingOf(spotWith({ middle: [10_000, null, null], lines }), { kind: 'spot' })
    expect(toldAt(closeOf(4), CLOCK, REAL, drawing).paths).toBe('Edges 98.00 to 102.00  90 of 100 paths 98.50 to 101.50  Half of the paths 99.40 to 100.50  Middle unknown  Upper extreme 101.90  Normal 100.00')
  })

  it('reads a second of a per-second day as itself, and the paths at the last minute drawn before it', () => {
    const clock = dayClock({ first_ts: OPEN + 1_000, last_ts: closeOf(5) }, 1)
    const real = { candles: [{ ...candle(3, 100), start: closeOf(3) + 7_000 }], strikes: NO_STRIKES, position: closeOf(3) + 7_000, bars: false }
    expect(toldAt(closeOf(3) + 7_000, clock, real, DRAWING)).toMatchObject({ when: '09:18:07', real: '100.00' })
    expect(toldAt(closeOf(4) + 30_000, clock, real, DRAWING).paths).toContain('Edges 98.00 to 102.00')
  })

  it('breaks its lines between the levels, never between a name and its number', () => {
    const { paths } = toldKept(closeOf(5), CLOCK, REAL, DRAWING)
    expect(paths.split(/ +/).map((part) => part.replaceAll('\u00a0', ' '))).toEqual(['Edges 97.00 to 103.00', '90 of 100 paths 97.80 to 102.20', 'Half of the paths 99.10 to 100.80', 'Middle 100.20', 'Upper extreme 103.10', 'Normal 100.30', 'Lower extreme 97.20'])
  })

  it('holds no percentage', () => {
    const every = [null, 1, 2, 3, 4, 5].map((minute) => toldAt(minute === null ? null : closeOf(minute), CLOCK, REAL, DRAWING))
    expect(every.flatMap(Object.values).filter((text: string) => text.includes('%'))).toEqual([])
    expect(every[5].paths).toContain('Edges')
  })
})

describe('the price a shared pointer stands at', () => {
  it("is the bar's close, then the middle of the paths, and the newest close where neither is known", () => {
    expect(priceAt(closeOf(1), CLOCK, REAL, DRAWING)).toBe(24_400)
    expect(priceAt(closeOf(5), CLOCK, REAL, DRAWING)).toBe(100.2)
    expect(priceAt(closeOf(5), CLOCK, REAL, null)).toBe(24_431.2)
    expect(priceAt(closeOf(5), CLOCK, { ...REAL, candles: [] }, null)).toBeNull()
  })
})
