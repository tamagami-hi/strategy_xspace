import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Candle } from '../../../src/replay/charts/candles'
import { Legend, type Reading } from '../../../src/replay/charts/Legend'
import { ATM, at } from '../fixtures'

const CANDLE: Candle = { start: at(60), open: 25_001.5, high: 25_040, low: 24_990.25, close: 25_010, seconds: 60 }
const READING: Reading = { candle: CANDLE, before: 25_000, strike: null }

function legend(reading: Reading | null, more: { candles?: boolean; position?: number } = {}) {
  const { container } = render(
    <Legend name="NIFTY spot" reading={reading} width={60} position={more.position ?? at(130)} candles={more.candles ?? true} />,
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

  it('says there is no price yet, never a zero', () => {
    expect(text(legend(null))).toBe('NIFTY spotno price yet')
  })
})
