import { render, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Candle } from '../../../src/replay/charts/candles'
import { Legend, type LegendVwap, type Reading } from '../../../src/replay/charts/Legend'
import { ATM, at } from '../fixtures'

const CANDLE: Candle = { start: at(60), open: 25_001.5, high: 25_040, low: 24_990.25, close: 25_010, seconds: 60 }
const READING: Reading = { candle: CANDLE, before: 25_000, strike: null }
const COLOUR = 'rgb(18, 52, 86)'

function legend(reading: Reading | null, more: { candles?: boolean; position?: number; vwap?: LegendVwap } = {}) {
  const { container } = render(
    <Legend name="NIFTY spot" reading={reading} width={60} position={more.position ?? at(130)} candles={more.candles ?? true} vwap={more.vwap} />,
  )
  return container.querySelector('p') as HTMLElement
}

function text(element: HTMLElement) {
  return (element.textContent ?? '').replace(/\s+/g, ' ').trim()
}

describe('Legend', () => {
  it('reads a candle: its open, high, low and close, and its change from the bar before', () => {
    const shown = legend(READING)
    expect(text(shown)).toBe('NIFTY spotO 25,001.50H 25,040.00L 24,990.25C 25,010.00+10.00 (+0.04%)')
    expect(shown.querySelector('[data-tone]')).toHaveAttribute('data-tone', 'gain')
  })

  it('reads a fall as a loss, and no change as neither', () => {
    const fall = legend({ ...READING, before: 25_020 })
    expect(text(fall)).toContain('-10.00 (-0.04%)')
    expect(fall.querySelector('[data-tone]')).toHaveAttribute('data-tone', 'loss')
    const flat = legend({ ...READING, before: CANDLE.close })
    expect(text(flat)).toContain('0.00 (0.00%)')
    expect(flat.querySelector('[data-tone]')).toBeNull()
  })

  it('names no change from a bar there is not', () => {
    expect(text(legend({ ...READING, before: null }))).not.toContain('%')
  })

  it('reads a line by its close alone', () => {
    const shown = text(legend(READING, { candles: false }))
    expect(shown).toContain('25,010.00')
    expect(shown).not.toMatch(/[OHLC] \d/)
  })

  it('names the strike an ATM straddle follows', () => {
    expect(text(legend({ ...READING, strike: ATM }))).toContain('strike 25,000')
    expect(text(legend(READING))).not.toContain('strike')
  })

  it('says how many seconds a closed bar holds when some are missing, and nothing of one still forming', () => {
    const gapped = { ...READING, candle: { ...CANDLE, seconds: 47 } }
    expect(text(legend(gapped, { position: at(120) }))).toContain('47 of 60 seconds captured')
    expect(text(legend(gapped, { position: at(119) }))).not.toContain('captured')
    expect(text(legend(READING, { position: at(120) }))).not.toContain('captured')
  })

  it("reads VWAP's value at the candle it reads, in VWAP's colour, as it writes a price", () => {
    const shown = legend(READING, { vwap: { value: 25_004.125, colour: COLOUR } })
    expect(text(shown)).toBe('NIFTY spotO 25,001.50H 25,040.00L 24,990.25C 25,010.00+10.00 (+0.04%)VWAP 25,004.13')
    expect(within(shown).getByText('VWAP 25,004.13')).toHaveStyle({ color: COLOUR })
    expect(text(legend(READING, { candles: false, vwap: { value: 1_02_345.6, colour: COLOUR } }))).toContain('VWAP 1,02,345.60')
  })

  it("says VWAP is unknown at a candle where it is, and keeps VWAP's room while the line has not reached it", () => {
    const unknown = legend(READING, { vwap: { value: null, colour: COLOUR } })
    expect(text(unknown)).toContain('VWAP unknown')
    const known = legend(READING, { vwap: { value: 25_004, colour: COLOUR } }).querySelector('[data-vwap]')
    const waiting = legend(READING, { vwap: { value: undefined, colour: COLOUR } }).querySelector('[data-vwap]')
    expect(unknown.querySelector('[data-vwap]')?.className).toBe(known?.className)
    expect(waiting?.className).toBe(known?.className)
    expect(waiting?.textContent).toBe('')
    expect(text(legend(READING))).not.toContain('VWAP')
  })

  it("keeps the change's room on a candle with no bar before, so VWAP beside it never moves", () => {
    const vwap = { value: 25_004, colour: COLOUR }
    const slots = (shown: HTMLElement) => [...shown.children].map((child) => child.className)
    const first = legend({ ...READING, before: null }, { vwap })
    expect(slots(first)).toEqual(slots(legend(READING, { vwap })))
    expect(slots(first)).toEqual(slots(legend({ ...READING, before: 0 }, { vwap })))
    expect(text(first)).not.toContain('%')
  })

  it('says there is no price yet, never a zero', () => {
    expect(text(legend(null))).toBe('NIFTY spotno price yet')
  })
})
