import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { BuilderForm } from '../../src/builder/BuilderForm'
import { type Draft, straddle } from '../../src/builder/draft'
import { fromDocument } from '../../src/builder/fromDocument'
import { inPlainWords } from '../../src/builder/plainWords'
import { blankSide } from '../../src/builder/SidesFields'
import { json, serve } from '../pages/admin/serve'
import { CATALOGUE } from './catalogue'
import { VALIDATE, open, preview, section, type } from './form'
import { SPIKE_PAIR } from './spikePair'

const LOSS = 'mtm < -500'

function side(number: number) {
  return within(screen.getByRole('group', { name: `Side ${number}` }))
}

async function chooseSides() {
  await userEvent.click(screen.getByRole('radio', { name: 'Sides, each its own expression' }))
}

async function book(name: 'One shared book' | 'Each side its own book') {
  await userEvent.click(section('Entry').getByRole('radio', { name }))
}

function names(region: string) {
  const radios = within(screen.getByRole('region', { name: region })).getAllByRole('radio')
  return new Set(radios.map((radio) => (radio as HTMLInputElement).name))
}

describe('the review of the books in the builder', () => {
  it('keeps an expression on one line: Enter adds nothing and a pasted line break is a space', async () => {
    await open()
    await chooseSides()
    const field = side(1).getByLabelText('Side 1 expression')
    await userEvent.type(field, 'spot > {Enter}25000')
    expect(preview().entry.sides[0].expr).toBe('spot > 25000')
    await userEvent.clear(field)
    await userEvent.paste('spot\n>\r\n25000')
    expect(preview().entry.sides[0].expr).toBe('spot > 25000')
  })

  it('ties an expression box to its problems, and gives it two rows where it cannot size itself', async () => {
    const problem = { path: '/entry/sides/0/expr', problem: 'E_EXPR_PARSE', message: 'at 6: expected a value' }
    await open({ [`POST ${VALIDATE}`]: json({ error: { code: 'validation_failed', message: 'refused', details: [problem] } }, 400) })
    await chooseSides()
    const field = side(1).getByLabelText('Side 1 expression')
    expect(field).toHaveAttribute('rows', '2')
    expect(field).not.toHaveAttribute('aria-describedby')
    await type(field, 'spot >')
    await screen.findByRole('list', { name: 'Side 1 expression: problems' }, { timeout: 2000 })
    expect(field).toHaveAccessibleDescription('at 6: expected a value')
  })

  it('explains both books before one is chosen', async () => {
    await open()
    await chooseSides()
    expect(section('Entry').getByRole('radio', { name: 'One shared book' })).toBeChecked()
    expect(section('Entry').getByText(/^One shared book: /)).toBeInTheDocument()
    expect(section('Entry').getByText(/^Each side its own book: /)).toBeInTheDocument()
  })

  it('names every radio group apart in two builders on one page', async () => {
    serve({ 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    const draft: Draft = { ...straddle(), entry: 'between', entryKind: 'condition_sides', sides: [blankSide('side-1'), blankSide('side-2')] }
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    const form = (name: string) => (
      <section aria-label={name}>
        <BuilderForm draft={draft} update={() => undefined} issues={[]} sectionIds={name} />
      </section>
    )
    render(
      <QueryClientProvider client={client}>
        {form('first')}
        {form('second')}
      </QueryClientProvider>,
    )
    await waitFor(() => expect(screen.getAllByRole('radio', { name: 'NIFTY' })).toHaveLength(2))
    const first = names('first')
    expect(first.size).toBe(4)
    expect([...first].filter((each) => names('second').has(each))).toEqual([])
  })

  it('says under one shared book which side keeps a cap or exits that it does not save', async () => {
    await open()
    await chooseSides()
    expect(section('Entry').queryByText(/does not save/)).not.toBeInTheDocument()
    await book('Each side its own book')
    await type(side(1).getByLabelText('Side 1 entries a day, at most'), '1')
    expect(section('Entry').queryByText(/does not save/)).not.toBeInTheDocument()
    await book('One shared book')
    expect(section('Entry').getByText('Side 1 keeps a cap, a stop or exit conditions here that one shared book does not save.')).toBeInTheDocument()
    await book('Each side its own book')
    await userEvent.click(side(2).getByRole('button', { name: 'Add an exit condition to side 2' }))
    await book('One shared book')
    expect(section('Entry').getByText('Side 1 and side 2 keep a cap, a stop or exit conditions here that one shared book does not save.')).toBeInTheDocument()
  })

  it('drops a removed leg from its side, and keeps that side its cap and exits', async () => {
    await open()
    await chooseSides()
    await book('Each side its own book')
    await userEvent.click(within(side(1).getByRole('group', { name: 'Side 1 opens' })).getByLabelText('pe_short'))
    await type(side(1).getByLabelText('Side 1 entries a day, at most'), '1')
    await userEvent.click(side(1).getByRole('button', { name: 'Add an exit condition to side 1' }))
    await type(side(1).getByLabelText('Side 1 exit condition 1'), LOSS)
    await userEvent.click(screen.getByRole('button', { name: 'Remove leg 2' }))
    expect(preview().entry.sides[0]).toEqual({ expr: '', open: [], max_entries: 1, exit_conditions: [{ expr: LOSS, exit: 'all' }] })
    expect(within(side(1).getByRole('group', { name: 'Side 1 opens' })).queryByLabelText('pe_short')).not.toBeInTheDocument()
  })
})

describe('the review of the books in plain words', () => {
  const pair = fromDocument(SPIKE_PAIR)
  const [put, call] = pair.sides

  it('reads any cap equal to one as once a day', () => {
    const draft: Draft = { ...pair, maxEntries: '01', sides: [{ ...put, maxEntries: '1.0' }, { ...call, maxEntries: ' 1 ' }] }
    const words = inPlainWords(draft)
    expect(words[0]).toMatch(/, at most once a day\.$/)
    expect(words[2]).toMatch(/^Side 1 enters at most once a day and closes its legs when /)
    expect(words[3]).toBe('Side 2 enters at most once a day.')
  })

  it("says nothing of an exit condition left blank, a side's or the strategy's", () => {
    const blank = (expr: string) => [{ expr, exit: 'all' }]
    const draft: Draft = {
      ...pair,
      exits: blank('  '),
      sides: [
        { ...put, exits: [...blank(LOSS), ...blank(' ')] },
        { ...call, maxEntries: '', exits: blank('') },
      ],
    }
    const words = inPlainWords(draft)
    expect(words.slice(2, 4)).toEqual([`Side 1 enters at most once a day and closes its legs when ${LOSS} holds.`, 'Side 2 has no cap or exit condition of its own.'])
    expect(words.find((each) => each.startsWith('Exits at'))).toBe('Exits at 15:10.')
  })
})
