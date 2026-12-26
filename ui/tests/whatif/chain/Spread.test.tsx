import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import type { ChainPrice } from '../../../src/api/types/whatif'
import { forgetKept } from '../../../src/pages/shell/kept'
import { tradedAt } from '../../../src/whatif/chain/spreadWords'
import { held } from '../../pages/admin/serve'
import { CHAIN } from '../answers'
import { THREE } from '../timeAnswers'
import { chainAt, chainPath, openChain, priced } from './chainPage'

const WITHOUT = { [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE) }
const LEFT_OUT = 'Without the spread: whoever buys pays more, whoever sells gets less.'
const BELOW = 'In small type below each price: what a buyer pays, what a seller gets, on how many past days that spread rests, and the price at the start.'

beforeEach(() => forgetKept())

function measured(times: number, strikes = CHAIN.strikes) {
  return { [`GET ${chainPath('normal', THREE, undefined, times)}`]: chainAt('normal', THREE, { strikes }) }
}

function pick(name: string) {
  return userEvent.selectOptions(screen.getByRole('combobox', { name: 'The spread' }), name)
}

function call(strike: string) {
  return within(screen.getByRole('row', { name: new RegExp(`${strike}(?! [CP]E)`) })).getAllByRole('cell')[0]
}

function linesIn(cell: HTMLElement) {
  return [...cell.querySelectorAll('small')].map((each) => each.textContent)
}

async function openWith(strikes: readonly { strike_paise: number; ce: ChainPrice; pe: ChainPrice }[]) {
  const opened = openChain({ ...WITHOUT, ...measured(1, [...strikes]) })
  await screen.findByRole('table')
  await pick('As measured')
  await screen.findByText(BELOW)
  return opened
}

describe('what a buyer pays and a seller gets', () => {
  it.each([
    [10_030, 15, 10_038, 10_023],
    [10_030, 10, 10_035, 10_025],
    [10_030, 0, 10_030, 10_030],
    [5, 5, 8, 3],
  ])('are half a spread above and below %i with a spread of %i, one whole spread apart', (price, spread, buyer, seller) => {
    expect(tradedAt(priced(price, { spread_paise: spread }))).toEqual({ buyer, seller })
    expect(buyer - seller).toBe(spread)
  })

  it.each([
    [20, 40],
    [20, 150],
  ])('leave a seller nothing where half of the spread eats the price of %i: %i', (price, spread) => {
    expect(tradedAt(priced(price, { spread_paise: spread }))).toEqual({ buyer: price + spread / 2, seller: null })
  })

  it('are unknown where the price or the spread is', () => {
    expect(tradedAt(priced(null, { spread_paise: 10 }))).toBeNull()
    expect(tradedAt(priced(100))).toBeNull()
  })
})

describe('the spread in the chain', () => {
  it('is left out at first and said to be, with nothing of a buyer or a seller', async () => {
    openChain(WITHOUT)
    await screen.findByRole('table')
    expect(screen.getByRole('combobox', { name: 'The spread' })).toHaveDisplayValue('Left out')
    expect(screen.getByText(LEFT_OUT)).toBeVisible()
    expect(linesIn(call('19,950'))).toEqual(['97.55'])
    expect(screen.queryByText(/pays|gets \d/, { selector: 'small' })).not.toBeInTheDocument()
  })

  it('once switched on is asked for as measured, and stands below each price with its days', async () => {
    const { sent } = openChain({ ...WITHOUT, ...measured(1) })
    await screen.findByRole('table')
    await pick('As measured')
    await screen.findByText(BELOW)
    expect(sent.map(({ path }) => path)).toEqual([chainPath('normal', THREE), chainPath('normal', THREE, undefined, 1)])
    expect(linesIn(call('19,950'))).toEqual(['pays 100.38', 'gets 100.23', '12 days', 'start 97.55'])
    expect(within(call('19,950')).getByRole('button')).toHaveTextContent('100.30')
    expect(screen.queryByText(LEFT_OUT)).not.toBeInTheDocument()
  })

  it.each([
    ['3 times as wide', 3],
    ['10 times as wide', 10],
  ])('%s is asked for so, never worked out here, and says so', async (name, times) => {
    const wide = CHAIN.strikes.map((row) => ({ ...row, ce: { ...row.ce, spread_paise: 40, spread_days: 1 } }))
    openChain({ ...WITHOUT, ...measured(times, wide) })
    await screen.findByRole('table')
    await pick(name)
    expect(await screen.findByText(`The spread is ${times} times the one measured on those days.`)).toBeVisible()
    expect(linesIn(call('19,950')).slice(0, 3)).toEqual(['pays 100.50', 'gets 100.10', '1 day'])
  })

  it('keeps the start and the IV in their own columns where there is room', async () => {
    const { wide } = openChain({ ...WITHOUT, ...measured(1) })
    await screen.findByRole('table')
    await pick('As measured')
    await screen.findByText(BELOW)
    wide(34)
    const cells = within(screen.getByRole('row', { name: /19,950(?! [CP]E)/ })).getAllByRole('cell')
    expect(cells.map((each) => linesIn(each))).toEqual([[], [], ['pays 100.38', 'gets 100.23', '12 days'], ['pays 39.10', 'gets 39.00', '9 days'], [], []])
    expect(screen.getByText('In small type below each price: what a buyer pays, what a seller gets, and on how many past days that spread rests.')).toBeVisible()
  })

  it('that no day measured is unknown and says why, once for all prices of that reason and never as 0', async () => {
    const none = { missing: { spread: 'no_day_measured' } } as const
    await openWith([{ strike_paise: 2_000_000, ce: priced(7100, none), pe: priced(5975, none) }])
    expect(linesIn(call('20,000'))).toEqual(['spread unknown', 'start 50.00'])
    expect(screen.getByText('20,000 CE and 20,000 PE without a known spread: no past day measured it.')).toBeVisible()
    expect(screen.queryByText(/ 0\.00| 0 days/)).not.toBeInTheDocument()
  })

  it('is not asked after where the price itself is unknown', async () => {
    const strikes = [{ strike_paise: 2_000_000, ce: priced(null, { missing: { price: 'no_smile' } }), pe: priced(5975, { spread_paise: 10, spread_days: 3 }) }]
    await openWith(strikes)
    expect(linesIn(call('20,000'))).toEqual(['start 50.00'])
    expect(screen.getByText('20,000 CE unknown: no option around the index traded at this minute.')).toBeVisible()
    expect(screen.queryByText(/without a known spread/)).not.toBeInTheDocument()
  })

  it('that leaves a seller nothing says so, and only then what it means', async () => {
    await openWith([{ strike_paise: 2_000_000, ce: priced(20, { spread_paise: 150, spread_days: 2 }), pe: priced(5975, { spread_paise: 10, spread_days: 3 }) }])
    expect(linesIn(call('20,000'))).toEqual(['pays 0.95', 'gets nothing', '2 days', 'start 50.00'])
    expect(screen.getByText('A seller gets nothing where half of the spread is as much as the price.')).toBeVisible()
  })

  it('shows no price of the answer before as one without a known spread, while its own is on its way', async () => {
    const answer = held()
    openChain({ ...WITHOUT, [`GET ${chainPath('normal', THREE, undefined, 1)}`]: answer.route })
    await screen.findByRole('table')
    await pick('As measured')
    expect(screen.queryByText(/spread unknown|without a known spread/)).not.toBeInTheDocument()
    answer.answer({ ...CHAIN, ts: THREE })
    expect(await screen.findByText(BELOW)).toBeVisible()
  })

  it('stays as chosen on another line, and is gone when left out again', async () => {
    const { sent } = openChain({ ...WITHOUT, ...measured(1), [`GET ${chainPath('upper', THREE, undefined, 1)}`]: chainAt('upper', THREE, { strikes: CHAIN.strikes }) })
    await screen.findByRole('table')
    await pick('As measured')
    await userEvent.click(screen.getByRole('radio', { name: 'Upper' }))
    await screen.findByRole('table', { name: 'Option chain on the upper line' })
    expect(sent.at(-1)?.path).toBe(chainPath('upper', THREE, undefined, 1))
    await userEvent.click(screen.getByRole('radio', { name: 'Normal' }))
    await pick('Left out')
    await waitFor(() => expect(linesIn(call('19,950'))).toEqual(['97.55']))
    expect(screen.getByText(LEFT_OUT)).toBeVisible()
  })
})
