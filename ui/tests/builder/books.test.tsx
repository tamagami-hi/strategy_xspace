import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt, signedIn } from '../support/routed'
import { CATALOGUE } from './catalogue'
import { VALIDATE, open, preview, section, type } from './form'
import { LADDER, PUT_ENTRY, SPIKE_PAIR } from './spikePair'

const FALLING = 'spot < ago(spot, 15m)'
const RISING = 'spot > ago(spot, 15m)'
const LOSS = 'mtm < -500'
const STRATEGY = '/api/v1/strategies/s1'

function side(number: number) {
  return within(screen.getByRole('group', { name: `Side ${number}` }))
}

async function chooseSides() {
  await userEvent.click(screen.getByRole('radio', { name: 'Sides, each its own expression' }))
}

async function eachItsOwn() {
  await userEvent.click(section('Entry').getByRole('radio', { name: 'Each side its own book' }))
}

async function oneShared() {
  await userEvent.click(section('Entry').getByRole('radio', { name: 'One shared book' }))
}

async function addExit(number: number, expr: string) {
  await userEvent.click(side(number).getByRole('button', { name: `Add an exit condition to side ${number}` }))
  const count = side(number).getAllByLabelText(new RegExp(`^Side ${number} exit condition \\d+$`)).length
  await type(side(number).getByLabelText(`Side ${number} exit condition ${count}`), expr)
}

describe('books under a condition entry with sides, in the builder', () => {
  it('starts with one shared book, writes no books and shows no field of a side its own', async () => {
    await open()
    await chooseSides()
    expect(section('Entry').getByRole('radio', { name: 'One shared book' })).toBeChecked()
    expect(preview().entry).not.toHaveProperty('books')
    expect(side(1).queryByLabelText('Side 1 entries a day, at most')).not.toBeInTheDocument()
    expect(side(1).queryByRole('button', { name: 'Add an exit condition to side 1' })).not.toBeInTheDocument()
  })

  it("writes each side's book, its cap and its own exit conditions, the strategy's left as they were", async () => {
    await open()
    await chooseSides()
    await eachItsOwn()
    await type(side(1).getByLabelText('Side 1 expression'), FALLING)
    await userEvent.click(within(side(1).getByRole('group', { name: 'Side 1 opens' })).getByLabelText('pe_short'))
    await type(side(1).getByLabelText('Side 1 entries a day, at most'), '1')
    await addExit(1, LOSS)
    await type(side(2).getByLabelText('Side 2 expression'), RISING)
    await userEvent.click(within(side(2).getByRole('group', { name: 'Side 2 opens' })).getByLabelText('ce_short'))
    await type(side(2).getByLabelText('Side 2 entries a day, at most'), '1')
    await type(section('Entry').getByLabelText('Entries a day, at most'), '2')
    expect(preview().entry).toEqual({
      type: 'condition_sides',
      max_entries: 2,
      books: 'per_side',
      sides: [
        { expr: FALLING, open: ['pe_short'], max_entries: 1, exit_conditions: [{ expr: LOSS, exit: 'all' }] },
        { expr: RISING, open: ['ce_short'], max_entries: 1 },
      ],
    })
    expect(preview().exit_conditions).toEqual([])
    expect(screen.getByText(/Side 1 enters at most once a day and closes its legs when mtm < -500 holds\./)).toBeInTheDocument()
  })

  it("removes one of a side's exit conditions, and keeps its fields through one shared book and back", async () => {
    await open()
    await chooseSides()
    await eachItsOwn()
    await type(side(1).getByLabelText('Side 1 entries a day, at most'), '1')
    await addExit(1, LOSS)
    await addExit(1, FALLING)
    await userEvent.click(side(1).getByRole('button', { name: 'Remove side 1 exit condition 1' }))
    expect(side(1).getByLabelText('Side 1 exit condition 1')).toHaveValue(FALLING)
    expect(preview().entry.sides[0].exit_conditions).toEqual([{ expr: FALLING, exit: 'all' }])
    await oneShared()
    expect(preview().entry).not.toHaveProperty('books')
    expect(Object.keys(preview().entry.sides[0])).toEqual(['expr', 'open'])
    expect(side(1).queryByLabelText('Side 1 exit condition 1')).not.toBeInTheDocument()
    await eachItsOwn()
    expect(side(1).getByLabelText('Side 1 entries a day, at most')).toHaveValue('1')
    expect(side(1).getByLabelText('Side 1 exit condition 1')).toHaveValue(FALLING)
    expect(preview().entry.books).toBe('per_side')
  })

  it("shows the server's problem with a side's exit condition beside it", async () => {
    const problem = { path: '/entry/sides/0/exit_conditions/0/expr', problem: 'E_EXPR_PARSE', message: 'at 5: expected a value' }
    await open({ [`POST ${VALIDATE}`]: json({ error: { code: 'validation_failed', message: 'refused', details: [problem] } }, 400) })
    await chooseSides()
    await eachItsOwn()
    await addExit(1, 'mtm <')
    const problems = await screen.findByRole('list', { name: 'Side 1 exit condition 1: problems' }, { timeout: 2000 })
    expect(problems).toHaveTextContent('at 5: expected a value')
    expect(screen.queryByRole('list', { name: 'Side 1 expression: problems' })).not.toBeInTheDocument()
  })

  it('shows a long expression whole, wrapped in its field', async () => {
    await open()
    await chooseSides()
    await eachItsOwn()
    await userEvent.click(side(1).getByRole('button', { name: 'Add an exit condition to side 1' }))
    for (const label of ['Side 1 expression', 'Side 1 exit condition 1']) {
      expect(side(1).getByLabelText(label).tagName).toBe('TEXTAREA')
    }
    await userEvent.click(screen.getByRole('button', { name: 'Add an exit condition' }))
    expect(screen.getByLabelText('Exit condition 1').tagName).toBe('TEXTAREA')
  })
})

describe('a stored pair, each side its own book', () => {
  const DETAIL = {
    id: 's1',
    name: SPIKE_PAIR.name,
    description: '',
    latest_version: 1,
    archived: false,
    created_ts: 0,
    updated_ts: 0,
    versions: [{ version: 1, created_ts: Date.UTC(2026, 11, 2) }],
    copied_from: null,
    owner_username: 'ann',
  }

  it('opens in the form with every field in place, and saves unchanged as the next version', async () => {
    const { sent } = renderAt('/strategies/s1', {
      'GET /api/v1/auth/me': signedIn('user'),
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`GET ${STRATEGY}`]: json(DETAIL),
      [`GET ${STRATEGY}/versions/1`]: json({ version: 1, spec: SPIKE_PAIR, schema_version: 1, created_ts: 0 }),
      [`POST ${STRATEGY}/versions`]: json({ version: 2 }, 201),
      [`GET ${STRATEGY}/versions/2`]: json({ version: 2, spec: SPIKE_PAIR, schema_version: 1, created_ts: 0 }),
    })
    expect(await screen.findByText(/Side 2 enters at most once a day\./)).toBeInTheDocument()
    await userEvent.click(await screen.findByRole('button', { name: 'Edit as version 2' }))
    expect(section('Entry').getByRole('radio', { name: 'Each side its own book' })).toBeChecked()
    expect(side(1).getByLabelText('Side 1 expression')).toHaveValue(PUT_ENTRY)
    expect(side(1).getByLabelText('Side 1 entries a day, at most')).toHaveValue('1')
    expect(side(1).getByLabelText('Side 1 exit condition 1')).toHaveValue(LADDER)
    expect(side(2).getByLabelText('Side 2 entries a day, at most')).toHaveValue('1')
    expect(side(2).queryByLabelText('Side 2 exit condition 1')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Save as new version' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'POST', path: `${STRATEGY}/versions`, csrf: 'the-csrf', body: { spec: SPIKE_PAIR } })
  })
})
