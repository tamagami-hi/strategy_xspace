import { render, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Candle } from '../../../src/replay/charts/candles'
import { Legend, type LegendVwap, type Reading } from '../../../src/replay/charts/Legend'
import { ATM, at } from '../fixtures'

const CANDLE: Candle = { start: at(60), open: 25_001.5, high: 25_040, low: 24_990.25, close: 25_010, seconds: 60 }
const READING: Reading = { candle: CANDLE, before: 25_000, strike: null }
const COLOUR = 'rgb(18, 52, 86)'

interface More {
  candles?: boolean
  position?: number
  vwap?: LegendVwap
  strikeSlot?: boolean
}

function legend(reading: Reading | null, more: More = {}) {
  const { container } = render(
    <Legend
      name="NIFTY spot"
      reading={reading}
      width={60}
      position={more.position ?? at(130)}
      candles={more.candles ?? true}
      vwap={more.vwap}
      strikeSlot={more.strikeSlot ?? false}
    />,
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
    expect(waiting?.textContent).toBe('\u00a0')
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

  it('keeps a slot for every part a candle can show, whatever its values and whether seconds are missing', () => {
    const vwap = { value: 25_004, colour: COLOUR }
    const slots = (shown: HTMLElement) => [...shown.children].map((child) => child.className)
    const longest: Reading = {
      candle: { ...CANDLE, open: 1_01_999.99, high: 1_01_999.99, low: 2_000, close: 1_01_999.99, seconds: 59 },
      before: 2_000,
      strike: null,
    }
    const plain = legend(READING, { vwap, position: at(119) })
    const long = legend(longest, { vwap: { value: 9_99_999.99, colour: COLOUR }, position: at(120) })
    expect(text(long)).toContain('+99,999.99 (+5000.00%)')
    expect(text(long)).toContain('VWAP 9,99,999.99')
    expect(text(long)).toContain('59 of 60 seconds captured')
    expect(slots(long)).toEqual(slots(plain))
    expect([...plain.children].filter((child) => child.textContent === ''), 'an empty slot keeps its line').toEqual([])
    const atm = legend({ ...READING, strike: ATM }, { vwap, strikeSlot: true })
    expect(slots(legend(READING, { vwap, strikeSlot: true }))).toEqual(slots(atm))
  })

  it("names the ATM strike whose VWAP it is, in room kept for the longest", () => {
    const slots = (shown: HTMLElement) => [...shown.children].map((child) => child.className)
    const known = legend(READING, { vwap: { value: 339.78, colour: COLOUR, at: 2_585_000 } })
    expect(text(known)).toContain('VWAP 339.78 at 25,850 now')
    expect(known.querySelector('[data-vwap]')).toHaveAttribute('title', "The VWAP of the straddle at 25,850, the strike ATM at the replay's second")
    const unknown = legend(READING, { vwap: { value: null, colour: COLOUR, at: 2_585_000 } })
    expect(text(unknown)).toContain('VWAP unknown at 25,850 now')
    const none = legend(READING, { vwap: { value: undefined, colour: COLOUR, at: null } })
    expect(text(none)).toContain('VWAP unknown: no ATM strike now')
    const longest = legend(READING, { vwap: { value: 9_99_999.99, colour: COLOUR, at: 1_00_000_00 } })
    expect(text(longest)).toContain('VWAP 9,99,999.99 at 1,00,000 now')
    expect(slots(unknown)).toEqual(slots(known))
    expect(slots(none)).toEqual(slots(known))
    expect(slots(longest)).toEqual(slots(known))
    expect(known.querySelector('[data-vwap]')?.className).not.toBe(legend(READING, { vwap: { value: 339.78, colour: COLOUR } }).querySelector('[data-vwap]')?.className)
  })

  it('names a refused VWAP read in the place of its value', () => {
    const failed = legend(READING, { vwap: { value: undefined, colour: COLOUR, failed: new Error('the day could not be read') } })
    expect(within(failed).getByRole('alert')).toHaveTextContent('VWAP could not be read: the day could not be read')
    const before = legend(null, { vwap: { value: undefined, colour: COLOUR, failed: new Error('the day could not be read') } })
    expect(text(before)).toContain('VWAP could not be read: the day could not be read')
  })

  it('says there is no price yet, never a zero', () => {
    expect(text(legend(null))).toBe('NIFTY spotno price yet')
  })
})
