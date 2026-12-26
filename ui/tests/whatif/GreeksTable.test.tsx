import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { ReadingAnswer } from '../../src/api/types/whatif'
import { GreeksTable } from '../../src/whatif/GreeksTable'
import { READING, SETTING } from './answers'
import { MINUTE, THREE, TIME, TRUSTED } from './timeAnswers'

const NORMAL = READING.greeks?.lines.normal ?? null
const LINES = { lower: NORMAL, normal: NORMAL, upper: NORMAL, added: NORMAL, real: null }
const FIVE: ReadingAnswer = {
  ...TRUSTED,
  ts: THREE + 20 * MINUTE,
  greeks: { picture: READING.greeks?.picture ?? null, lines: LINES, missing: { real: 'not_reached_yet' } },
}

function shown(reading: ReadingAnswer, isPointed = true) {
  render(<GreeksTable reading={reading} isPointed={isPointed} setting={SETTING} />)
  return screen.getByRole('region', { name: 'The Greeks' })
}

function heads() {
  return screen.getAllByRole('columnheader').map((each) => each.textContent)
}

function measured(name: string) {
  const group = screen.getByRole('rowheader', { name: new RegExp(`^${name}`) }).closest('tbody') as HTMLElement
  return within(group).getAllByRole('cell').map((each) => each.textContent)
}

describe('the Greeks', () => {
  it("stand for the picture's minute and for each line at the pointer's minute", () => {
    shown(FIVE)
    expect(heads()).toEqual(['Now', 'Lower', 'Normal', 'Upper', 'Added'])
    expect(screen.getByText('Now is 15:00. The lines are read at 15:20, the minute last pointed at.')).toBeVisible()
    expect(measured('Delta')).toEqual(['-0.49', '-0.47', '-0.47', '-0.47', '-0.47'])
    expect(measured('Gamma')).toEqual(['0.0024', '0.0024', '0.0024', '0.0024', '0.0024'])
    expect(measured('Vega')[0]).toBe('₹5.20')
    expect(measured('50 points up')[0]).toBe('-₹21.45')
    expect(measured('50 points down')[0]).toBe('₹27.35')
  })

  it('has no column for a line that is not there, and says why one is not shown', () => {
    const { greeks } = TRUSTED
    const lines = greeks && { ...greeks.lines, lower: null, upper: null, added: null }
    const missing = { 'lines.lower': 'prices_not_passed', 'lines.upper': 'prices_not_passed', 'lines.added': 'no_added_line', 'lines.real': 'not_reached_yet' } as const
    const region = shown({ ...TRUSTED, greeks: greeks && lines && { ...greeks, lines, missing } })
    expect(heads()).toEqual(['Now', 'Normal'])
    expect(region).toHaveTextContent("Lower and upper are not shown: the rule's prices have not passed their test.")
    expect(region).not.toHaveTextContent('Added')
  })

  it('stands for the picture alone until a minute is pointed at', () => {
    const region = shown(FIVE, false)
    expect(heads()).toEqual(['Now'])
    expect(region).toHaveTextContent('Point at a minute in a chart to read the lines there.')
  })

  it('counts for a lot on one press, and offers no lot whose size is unknown', async () => {
    shown(FIVE)
    await userEvent.click(screen.getByRole('button', { name: 'A lot of 50' }))
    expect(screen.getByRole('button', { name: 'A lot of 50' })).toHaveAttribute('aria-pressed', 'true')
    expect(measured('Vega')[0]).toBe('₹260.00')
    expect(measured('Delta')[0]).toBe('-24.38')
  })

  it('says so when the lot size is unknown', () => {
    const region = shown({ ...FIVE, lot_units: null })
    expect(within(region).queryByRole('button')).not.toBeInTheDocument()
    expect(region).toHaveTextContent('The lot size is unknown, so nothing is counted for a lot.')
  })

  it("says how theta counts, and shows what time has taken along each line", () => {
    const region = shown(FIVE)
    expect(region).toHaveTextContent('For the next hour, counted by how much the market usually moves in it. The replay counts by the wall clock.')
    expect(measured('Theta')[0]).toBe('-₹1.25')
    expect(measured('Taken by time')).toEqual(['', '₹1.70', '₹1.65', '₹1.60', 'unknown'])
  })

  it.each([false, null])('shows neither theta nor time taken where that part of the day is not trusted (%s)', (trusted) => {
    const region = shown({ ...FIVE, time: { ...TIME, trusted } })
    expect(region).not.toHaveTextContent('₹1.25')
    expect(region).not.toHaveTextContent('Taken by time')
    expect(region).toHaveTextContent('Theta is not shown, as what time takes is not.')
    expect(measured('Delta')).toHaveLength(5)
  })

  it('says that the steps hold the volatility, until the rule may move the smile with them', () => {
    const region = shown(FIVE)
    expect(region).toHaveTextContent("With the smile moving along, the two steps are not shown: the rule's prices have not passed their test.")
  })

  it('shows the steps with the smile once they are there', () => {
    const picture = { ...(NORMAL as NonNullable<typeof NORMAL>), one_strike_up_with_the_smile_paise: -1980, one_strike_down_with_the_smile_paise: 2790, missing: {} }
    const region = shown({ ...FIVE, greeks: { picture, lines: { lower: null, normal: null, upper: null, added: null, real: null }, missing: {} } }, false)
    expect(measured('50 points up, the smile moving')).toEqual(['-₹19.80'])
    expect(region).not.toHaveTextContent('have not passed')
  })

  it('writes an unknown Greek as unknown', () => {
    const picture = { ...(NORMAL as NonNullable<typeof NORMAL>), delta: null }
    shown({ ...FIVE, greeks: { picture, lines: LINES, missing: {} } }, false)
    expect(measured('Delta')).toEqual(['unknown'])
  })
})
