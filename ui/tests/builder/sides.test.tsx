import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { type Draft, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument } from '../../src/builder/fromDocument'
import { inPlainWords } from '../../src/builder/plainWords'
import { changes, json } from '../pages/admin/serve'
import { VALIDATE, open, preview, section, type } from './form'

const FALLING = 'spot < ago(spot, 15m)'
const RISING = 'spot > ago(spot, 15m)'
const PAUSE_PAST_THE_CHECK_MS = 700

function side(number: number) {
  return within(screen.getByRole('group', { name: `Side ${number}` }))
}

function opens(number: number) {
  return within(side(number).getByRole('group', { name: `Side ${number} opens` }))
}

async function chooseSides() {
  await userEvent.click(screen.getByRole('radio', { name: 'Sides, each its own expression' }))
}

function sided(): Draft {
  return {
    ...straddle(),
    entry: 'between',
    entryKind: 'condition_sides',
    maxEntries: '2',
    sides: [
      { id: 'side-1', expr: FALLING, open: ['pe_short'], maxEntries: '', exits: [], stopKind: 'none', stop: '' },
      { id: 'side-2', expr: RISING, open: ['ce_short'], maxEntries: '', exits: [], stopKind: 'none', stop: '' },
    ],
  }
}

function refused(details: { path: string; problem: string; message: string }[]) {
  return {
    [`POST ${VALIDATE}`]: json({ error: { code: 'validation_failed', message: 'the strategy document is refused', details } }, 400),
  }
}

describe('a condition entry with sides', () => {
  it('writes each side as its expression and the legs it opens', async () => {
    await open()
    await chooseSides()
    await type(side(1).getByLabelText('Side 1 expression'), FALLING)
    await userEvent.click(opens(1).getByLabelText('pe_short'))
    await type(side(2).getByLabelText('Side 2 expression'), RISING)
    await userEvent.click(opens(2).getByLabelText('ce_short'))
    await type(section('Entry').getByLabelText('Entries a day, at most'), '2')
    expect(preview().entry).toEqual({
      type: 'condition_sides',
      max_entries: 2,
      sides: [
        { expr: FALLING, open: ['pe_short'] },
        { expr: RISING, open: ['ce_short'] },
      ],
    })
    expect(preview().timing.entry).toHaveProperty('between')
  })

  it('adds a side and removes one, and keeps at least one', async () => {
    await open()
    await chooseSides()
    await userEvent.click(section('Entry').getByRole('button', { name: 'Add a side' }))
    expect(preview().entry.sides).toHaveLength(3)
    await userEvent.click(side(1).getByRole('button', { name: 'Remove side 1' }))
    await userEvent.click(side(1).getByRole('button', { name: 'Remove side 1' }))
    expect(preview().entry.sides).toHaveLength(1)
    expect(side(1).getByRole('button', { name: 'Remove side 1' })).toBeDisabled()
  })

  it('keeps each side its own expression field when an earlier side is removed', async () => {
    const { sent } = await open({ [`POST ${VALIDATE}`]: json({ valid: true, warnings: [] }) })
    await chooseSides()
    await type(side(1).getByLabelText('Side 1 expression'), FALLING)
    await type(side(2).getByLabelText('Side 2 expression'), RISING)
    await waitFor(() => expect(side(2).getByText('No problem in the expression.')).toBeInTheDocument(), { timeout: 2000 })
    const checked = changes(sent).length
    await userEvent.click(side(1).getByRole('button', { name: 'Remove side 1' }))
    expect(side(1).getByLabelText('Side 1 expression')).toHaveValue(RISING)
    expect(side(1).getByText('No problem in the expression.')).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, PAUSE_PAST_THE_CHECK_MS))
    expect(changes(sent)).toHaveLength(checked)
  })

  it("shows the server's problem with a side's expression beside it", async () => {
    await open(refused([{ path: '/entry/sides/1/expr', problem: 'E_EXPR_PARSE', message: 'at 6: expected a value' }]))
    await chooseSides()
    await type(side(2).getByLabelText('Side 2 expression'), 'spot >')
    const problems = await screen.findByRole('list', { name: 'Side 2 expression: problems' }, { timeout: 2000 })
    expect(problems).toHaveTextContent('at 6: expected a value')
  })

  it('shows each sides code where it belongs and marks the chips it names', async () => {
    await open(
      refused([
        { path: '/legs/0', problem: 'E_LEG_NO_SIDE', message: 'no side opens this leg; each leg has one side' },
        { path: '/entry/sides/1/open/0', problem: 'E_LEG_TWO_SIDES', message: 'this leg is already opened by a side named before' },
        { path: '/entry/sides/0/open/1', problem: 'E_LEG_ID', message: 'a side opens a leg listed under legs, by its id' },
        { path: '/entry/sides', problem: 'E_TYPE', message: 'a sides entry has at least one side' },
      ]),
    )
    await chooseSides()
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    const legs = await screen.findByRole('list', { name: 'Legs: problems' })
    expect(legs).toHaveTextContent('Leg 1: no side opens this leg; each leg has one side')
    const entry = screen.getByRole('list', { name: 'Entry: problems' })
    expect(entry).toHaveTextContent('Entry, side 2, leg 1: this leg is already opened by a side named before')
    expect(entry).toHaveTextContent('Entry, side 1, leg 2: a side opens a leg listed under legs, by its id')
    expect(entry).toHaveTextContent('Entry, side: a sides entry has at least one side')
    expect(side(1).getByRole('group', { name: 'Side 1 opens' })).toHaveAttribute('aria-invalid', 'true')
    expect(side(2).getByRole('group', { name: 'Side 2 opens' })).toHaveAttribute('aria-invalid', 'true')
  })

  it('says under the sides which leg no side opens yet', async () => {
    await open()
    await chooseSides()
    expect(section('Entry').getByRole('status')).toHaveTextContent('No side opens ce_short and pe_short yet')
    await userEvent.click(opens(1).getByLabelText('pe_short'))
    await userEvent.click(opens(2).getByLabelText('ce_short'))
    expect(section('Entry').queryByRole('status')).not.toBeInTheDocument()
  })

  it('keeps the sides when the entry switches away and back', async () => {
    await open()
    await chooseSides()
    await type(side(1).getByLabelText('Side 1 expression'), FALLING)
    await userEvent.click(opens(1).getByLabelText('pe_short'))
    await userEvent.click(screen.getByRole('radio', { name: 'An expression' }))
    expect(preview().entry.type).toBe('condition')
    await chooseSides()
    expect(side(1).getByLabelText('Side 1 expression')).toHaveValue(FALLING)
    expect(opens(1).getByLabelText('pe_short')).toBeChecked()
    expect(preview().entry.sides[0]).toEqual({ expr: FALLING, open: ['pe_short'] })
  })

  it('names straddle_vwap in the help on what an expression reads', async () => {
    await open()
    await chooseSides()
    await userEvent.click(section('Entry').getByRole('button', { name: 'More about what an expression reads' }))
    expect(section('Entry').getByText(/straddle_vwap\(ref\)/)).toBeVisible()
  })

  it('reads back as the form wrote it, and a removed leg leaves every side', async () => {
    const written = toDocument(sided())
    expect(toDocument(fromDocument(written))).toEqual(written)
    expect(fromDocument(written).sides).toEqual(sided().sides)
    await open()
    await chooseSides()
    await userEvent.click(opens(1).getByLabelText('ce_short'))
    await userEvent.click(screen.getByRole('button', { name: 'Remove leg 1' }))
    expect(preview().entry.sides[0].open).toEqual([])
  })

  it('says each side and the legs it opens in plain words', () => {
    expect(inPlainWords(sided())[0]).toBe(
      `Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY between 09:20 and 09:30, opening pe_short when ${FALLING} turns true, or ce_short when ${RISING} turns true, at most 2 times a day.`,
    )
  })

  it('says a side that opens no leg and an empty expression as such', () => {
    const empty = { ...sided(), maxEntries: '', sides: [{ id: 'side-1', expr: ' ', open: [], maxEntries: '', exits: [], stopKind: 'none' as const, stop: '' }] }
    expect(inPlainWords(empty)[0]).toBe(
      'Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY between 09:20 and 09:30, opening no leg when its expression turns true.',
    )
    const two = { ...sided(), sides: [{ ...sided().sides[0], open: ['pe_short', 'ce_short'] }, sided().sides[1]] }
    expect(inPlainWords(two)[0]).toContain(`opening pe_short and ce_short when ${FALLING} turns true, or ce_short when ${RISING} turns true`)
  })
})
