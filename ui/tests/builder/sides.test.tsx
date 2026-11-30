import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { type Draft, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument } from '../../src/builder/fromDocument'
import { inPlainWords } from '../../src/builder/plainWords'
import { json } from '../pages/admin/serve'
import { VALIDATE, open, preview, section, type } from './form'

const FALLING = 'spot < ago(spot, 15m)'
const RISING = 'spot > ago(spot, 15m)'

function side(number: number) {
  return within(screen.getByRole('group', { name: `Side ${number}` }))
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
      { expr: FALLING, open: ['pe_short'] },
      { expr: RISING, open: ['ce_short'] },
    ],
  }
}

describe('a condition entry with sides', () => {
  it('writes each side as its expression and the legs it opens', async () => {
    await open()
    await chooseSides()
    await type(side(1).getByLabelText('Side 1 expression'), FALLING)
    await userEvent.click(within(side(1).getByRole('group', { name: 'Side 1 opens' })).getByLabelText('pe_short'))
    await type(side(2).getByLabelText('Side 2 expression'), RISING)
    await userEvent.click(within(side(2).getByRole('group', { name: 'Side 2 opens' })).getByLabelText('ce_short'))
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

  it('adds a side and removes one', async () => {
    await open()
    await chooseSides()
    await userEvent.click(section('Entry').getByRole('button', { name: 'Add a side' }))
    expect(preview().entry.sides).toHaveLength(3)
    await userEvent.click(side(1).getByRole('button', { name: 'Remove side 1' }))
    expect(preview().entry.sides).toHaveLength(2)
  })

  it("shows the server's problem with a side's expression beside it", async () => {
    await open({
      [`POST ${VALIDATE}`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the strategy document is refused',
            details: [{ path: '/entry/sides/1/expr', problem: 'E_EXPR_PARSE', message: 'at 6: expected a value' }],
          },
        },
        400,
      ),
    })
    await chooseSides()
    await type(side(2).getByLabelText('Side 2 expression'), 'spot >')
    const problems = await screen.findByRole('list', { name: 'Side 2 expression: problems' }, { timeout: 2000 })
    expect(problems).toHaveTextContent('at 6: expected a value')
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
    await userEvent.click(within(side(1).getByRole('group', { name: 'Side 1 opens' })).getByLabelText('ce_short'))
    await userEvent.click(screen.getByRole('button', { name: 'Remove leg 1' }))
    expect(preview().entry.sides[0].open).toEqual([])
  })

  it('says each side and the legs it opens in plain words', () => {
    expect(inPlainWords(sided())[0]).toBe(
      `Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY between 09:20 and 09:30, opening pe_short when ${FALLING} turns true, or ce_short when ${RISING} turns true, at most 2 times a day.`,
    )
  })
})
