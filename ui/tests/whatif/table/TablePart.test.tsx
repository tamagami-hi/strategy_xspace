import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { TableAnswer, WorthRow } from '../../../src/api/types/whatifTable'
import { dropKept } from '../../../src/pages/shell/kept'
import type { WhatIfPartProps } from '../../../src/whatif/part'
import { TablePart } from '../../../src/whatif/table/TablePart'
import { stubIntersections } from '../intersection'
import { partProps } from '../timeAnswers'
import { NOW, SETTLEMENT, TABLE, rowOf } from './answeredTable'

const CHAIN = { expiry: '2023-03-16', strikes: [1_990_000, 1_995_000, 2_000_000, 2_005_000, 2_010_000] }
const PASSED = [{ way: 'below', paise: 1_962_340, missing: null }, { way: 'above', paise: null, missing: 'level_not_good_enough' }] as const

type Asked = Record<string, string>

function open(answer: (asked: Asked) => Partial<TableAnswer> = () => ({}), more: Partial<WhatIfPartProps> = {}, isSeen = true) {
  const asked: Asked[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string) => {
      const each = Object.fromEntries(new URL(path, 'http://test').searchParams)
      asked.push(each)
      return Response.json({ ...TABLE, contract: each.contract, ...answer(each) })
    }),
  )
  const seen = stubIntersections()
  const props = partProps(more)
  const session = { ...props.session, chain: CHAIN, ...more.session }
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const page = (now: Partial<WhatIfPartProps>) => (
    <QueryClientProvider client={client}>
      <TablePart {...props} {...now} session={session} />
    </QueryClientProvider>
  )
  const view = render(page({}))
  seen.show(() => isSeen)
  return { asked, seen, show: (now: Partial<WhatIfPartProps>) => view.rerender(page(now)) }
}

function card(name = '20,000 straddle') {
  return within(screen.getByRole('article', { name }))
}

async function type(name: string, text: string) {
  fireEvent.change(card().getByLabelText(name), { target: { value: text } })
}

beforeEach(() => dropKept('whatif'))

describe('the tab Table', () => {
  it('begins with the straddle nearest to the index, says whose price it is, and asks once', async () => {
    const { asked } = open()
    expect(screen.getByText('What an option is worth if NIFTY stands there at that time. By our price rule, not how likely it is. "Now" counts the move as made in a quarter of an hour.')).toBeVisible()
    expect(await screen.findByText('At 162.40 the market counts with a volatility of 13.1%. Price to see: its highest since 9:30, at 09:47.')).toBeVisible()
    expect(asked).toEqual([{ contract: 'straddle:2000000', step: '10000', version: '1' }])
    expect(['NIFTY', 'Price now', 'Time', 'Price to see'].map((name) => (card().getByLabelText(name) as HTMLInputElement).value)).toEqual(['20004.5', '162.40', '13:30', '188.90'])
    expect(card().getByText('with the replay')).toBeVisible()
  })

  it('has the levels down the side, the highest on top, a column for each time and the end, and a number in every cell', async () => {
    open()
    const table = within(await screen.findByRole('table'))
    expect(table.getAllByRole('columnheader').map((each) => each.textContent)).toEqual(['NIFTYfrom now', '13:30now', '13:4515 min', '14:0030 min', '14:301 h', '15:001½ h', 'End16 Mar'])
    const levels = table.getAllByRole('rowheader')
    expect(levels.map((each) => each.textContent)).toEqual(['20,200+195', '20,150+145', '20,100+95', '20,050+45', '20,000−5', '19,950−55', '19,900−105', '19,850−155', '19,800−205'])
    expect(levels.map((each) => each.closest('tr')?.dataset.near)).toEqual(['false', 'false', 'false', 'false', 'true', 'false', 'false', 'false', 'false'])
    const cells = table.getAllByRole('button')
    expect(cells).toHaveLength(54)
    expect(cells.every((each) => /\d/.test(each.textContent ?? ''))).toBe(true)
    expect(table.getByRole('button', { name: 'NIFTY at 19,800 at 14:00: 239' })).toHaveAttribute('data-tone', 'more-2')
  })

  it('shows neither the level that a price needs nor its colour before they are judged', async () => {
    open()
    await screen.findByRole('table')
    expect(screen.queryByText(/needs/)).not.toBeInTheDocument()
    expect(screen.queryByText('your price is back')).not.toBeInTheDocument()
    expect(document.querySelector('td [data-tone="back"]')).toBeNull()
  })

  it('shows them once they are, with words where the level has failed, and colours only on the side that passed', async () => {
    open(() => ({ rows: [rowOf({ needs: PASSED }), SETTLEMENT] }))
    expect(await screen.findByRole('rowheader', { name: '189needs' })).toBeVisible()
    expect(screen.getAllByRole('row').at(-1)).toHaveTextContent('189needs19,623??')
    expect(screen.getByText('? on past days the level was not close enough')).toBeVisible()
    expect(screen.getByText('your price is back')).toBeVisible()
    const backs = [...document.querySelectorAll('td [data-tone="back"]')].map((each) => each.getAttribute('aria-label'))
    expect(backs).toEqual(['NIFTY at 19,850 at 14:00: 208', 'NIFTY at 19,800 at 14:00: 239'])
  })

  it('marks a cell that is not known, and says why below', async () => {
    const paise = [null, ...rowOf().paise.slice(1)]
    const missing = ['out_of_reach', ...rowOf().missing.slice(1)] as WorthRow['missing']
    open(() => ({ rows: [rowOf({ paise, missing }), SETTLEMENT] }))
    expect(await screen.findByRole('button', { name: 'NIFTY at 19,800 at 14:00: not known' })).toHaveTextContent('?')
    expect(screen.getByText('? it lies further than 3% from the market')).toBeVisible()
  })

  it('splits the pressed cell into its three parts and tells what one lot gains', async () => {
    open()
    const split = within(await screen.findByRole('region', { name: 'The pressed cell' }))
    expect(split.getByText('NIFTY at 20,000 at 14:30: 158, 4.1 less than now')).toBeVisible()
    await userEvent.click(screen.getByRole('button', { name: 'NIFTY at 19,800 at 14:00: 239' }))
    expect(split.getByText('NIFTY at 19,800 at 14:00: 239, 77 more than now')).toBeVisible()
    expect(split.getAllByRole('definition').map((each) => each.textContent)).toEqual(['+80', '−2.7', '−0.7'])
    expect(split.getByText('238.90 = 200.00 worth then + 38.90 time value')).toBeVisible()
    expect(split.getByText('One lot of each: buyer +₹3,825, seller −₹3,825. Charges and spread are left out.')).toBeVisible()
    expect(screen.getByRole('button', { pressed: true, name: /^NIFTY at/ })).toHaveAccessibleName('NIFTY at 19,800 at 14:00: 239')
  })
})

describe('the column of now', () => {
  it('says that no time has passed, and that the price now and the other parts are the cell', async () => {
    open()
    const split = within(await screen.findByRole('region', { name: 'The pressed cell' }))
    await userEvent.click(screen.getByRole('button', { name: 'NIFTY at 19,800 at 13:30: 242' }))
    expect(split.getAllByRole('definition').map((each) => each.textContent)).toEqual(['+80', 'no time has passed', '−0.7'])
    expect(split.getByText('241.55 = 200.00 worth now + 41.55 time value')).toBeVisible()
  })
})

describe('on a running day', () => {
  const RUNNING = { ...partProps().session, live: { snapshot: false, what_if: null } }

  function after(ms: number) {
    return act(() => vi.advanceTimersByTimeAsync(ms))
  }

  function following() {
    let second = 0
    const answer = (asked: Asked) => {
      const ts = NOW + second * 1_000
      const price = asked.price === undefined ? 16_240 + 10 * second : Number(asked.price)
      const rows = (TABLE.rows ?? []).map((row) => ({ ...row, ts: row.ts + second * 1_000 }))
      return { rows, now: { ...TABLE.now, ts, price_paise: price } }
    }
    return { answer, move: (to: number) => (second = to) }
  }

  beforeEach(() => void vi.useFakeTimers({ shouldAdvanceTime: true, now: NOW }))
  afterEach(() => void vi.useRealTimers())

  it('follows every price once a second, and keeps the button that is being pressed', async () => {
    const { answer, move } = following()
    const { asked } = open(answer, { session: RUNNING })
    const cell = await screen.findByRole('button', { name: 'NIFTY at 19,800 at 14:00: 239' })
    expect(asked).toEqual([{ contract: 'straddle:2000000', step: '10000', version: '1', live: 'true' }])
    for (const second of [1, 2, 3]) {
      move(second)
      await after(1_000)
      await waitFor(() => expect(card().getByLabelText('Price now')).toHaveValue((16_240 + 10 * second) / 100))
      expect(asked.length).toBeGreaterThan(second)
      expect(asked.length).toBeLessThanOrEqual(2 + (Date.now() - NOW) / 1_000)
    }
    expect(cell).toBeInTheDocument()
    expect(card().getByText('live')).toBeVisible()
  })

  it('moves no figure under the hand that types it, and goes on with the others', async () => {
    const { answer, move } = following()
    const { asked } = open(answer, { session: RUNNING })
    await screen.findByRole('table')
    const field = card().getByLabelText('Price now')
    fireEvent.focus(field)
    move(1)
    await after(1_000)
    await waitFor(() => expect(asked.length).toBeGreaterThan(1))
    expect(field).toHaveValue(162.4)
    fireEvent.blur(field)
    expect(field).toHaveValue(162.5)
    await type('Price now', '210')
    await after(500)
    await waitFor(() => expect(asked.at(-1)).toMatchObject({ price: '21000', live: 'true' }))
  })

  it('asks less often once the prices have stopped for a minute, and not at all out of sight', async () => {
    const { answer } = following()
    const { asked, seen } = open(answer, { session: RUNNING })
    await screen.findByRole('table')
    await after(61_000)
    const many = asked.length
    await after(9_000)
    expect(asked.length - many).toBeLessThanOrEqual(1)
    await after(20_000)
    expect(asked.length - many).toBeGreaterThanOrEqual(2)
    act(() => seen.show(() => false))
    const last = asked.length
    await after(30_000)
    expect(asked).toHaveLength(last)
  })

  it.each([
    ['a past day', undefined],
    ['a snapshot', { snapshot: true, what_if: null }],
  ])('and only there: %s is asked once', async (_, live) => {
    const { asked } = open(undefined, { session: { ...RUNNING, live } })
    await screen.findByRole('table')
    await after(5_000)
    expect(asked).toEqual([{ contract: 'straddle:2000000', step: '10000', version: '1' }])
  })
})

describe('typed figures', () => {
  it('take the place of the market, each by itself, and one press goes back', async () => {
    const { asked } = open()
    await screen.findByRole('table')
    await type('Price now', '210')
    expect(card().getByLabelText('Price now')).toHaveAttribute('data-typed', 'true')
    expect(card().getByLabelText('NIFTY')).toHaveAttribute('data-typed', 'false')
    await waitFor(() => expect(asked).toHaveLength(2))
    expect(asked[1]).toEqual({ contract: 'straddle:2000000', step: '10000', version: '1', price: '21000' })
    await userEvent.click(screen.getByRole('button', { name: 'Back to the replay' }))
    expect(card().getByLabelText('Price now')).toHaveValue(162.4)
    expect(card().getByText('with the replay')).toBeVisible()
  })

  it('that mean nothing are named beside their field, and nothing is asked', async () => {
    const { asked } = open()
    await screen.findByRole('table')
    await type('NIFTY', '-5')
    expect(screen.getByRole('alert')).toHaveTextContent('Enter where NIFTY stands.')
    expect(card().getByLabelText('NIFTY')).toHaveAccessibleDescription('Enter where NIFTY stands.')
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 400))
    expect(asked).toHaveLength(1)
  })

  it('follow the market again when their field is left empty', async () => {
    open()
    await screen.findByRole('table')
    const field = card().getByLabelText('Price to see')
    await type('Price to see', '')
    expect(field).toHaveValue(null)
    fireEvent.blur(field)
    expect(field).toHaveValue(188.9)
  })

  it('say what is missing where the rule was never measured, and ask for a price', async () => {
    open((asked) => (asked.index === undefined ? {} : { rows: null, missing: 'out_of_reach' }))
    await screen.findByRole('table')
    await type('NIFTY', '21500')
    expect(await screen.findByText(/^Our rule was measured up to 3% away .* Type what the option costs there too/)).toBeVisible()
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
  })

  it('offer a higher price from before half past nine by name, and take it only on a press', async () => {
    const early = { paise: 47_060, ts: 1678852080000 }
    const { asked } = open((each) => ({ higher_before_half_past_nine: early, ...(each.wanted === undefined ? {} : { wanted_paise: Number(each.wanted) }) }))
    expect(await screen.findByText(/Before 9:30 it cost 470.60./)).toBeVisible()
    await userEvent.click(screen.getByRole('button', { name: 'Take 470.60' }))
    await waitFor(() => expect(asked.at(-1)).toMatchObject({ wanted: '47060' }))
    expect(await screen.findByText(/Price to see: typed by you\.$/)).toBeVisible()
    expect(screen.queryByRole('button', { name: /^Take/ })).not.toBeInTheDocument()
  })
})

describe('the choices', () => {
  it('fold out, and change the distance of the levels, what the cells show and where volatility goes', async () => {
    const { asked } = open()
    await screen.findByRole('table')
    expect(screen.queryByLabelText('Levels apart')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Choices' }))
    await userEvent.selectOptions(screen.getByLabelText('Cells show'), 'seller')
    expect(screen.getByRole('button', { name: 'NIFTY at 19,800 at 14:00: −3,825' })).toBeVisible()
    await userEvent.selectOptions(screen.getByLabelText('Levels apart'), '5000')
    await userEvent.selectOptions(screen.getByLabelText('Volatility'), 'own')
    await userEvent.selectOptions(screen.getByLabelText('Reached within'), '30')
    fireEvent.change(screen.getByLabelText('My volatility, in %'), { target: { value: '30' } })
    await waitFor(() => expect(asked.at(-1)).toEqual({ contract: 'straddle:2000000', step: '5000', version: '1', volatility: '0.3', within: '30' }))
    fireEvent.change(screen.getByLabelText('My volatility, in %'), { target: { value: '0' } })
    expect(screen.getByRole('alert')).toHaveTextContent('Enter a volatility from 1 to 500 percent.')
  })

  it('put volatility across in place of time, at a minute of choice', async () => {
    const hot = [0.8, 1, 2].map((times) => rowOf({ times, minutes: 0, iv: 0.1 * times }))
    const { asked } = open((each) => (each.side === 'volatility' ? { rows: hot } : {}))
    await screen.findByRole('table')
    await userEvent.click(screen.getByRole('button', { name: 'Volatility' }))
    expect(await screen.findByRole('columnheader', { name: '10.0%as now' })).toBeVisible()
    expect(screen.getAllByRole('columnheader').map((each) => each.textContent)).toEqual(['NIFTYfrom now', '8.0%0.8 times', '10.0%as now', '20.0%2 times'])
    await userEvent.click(screen.getByRole('button', { name: 'Choices' }))
    await userEvent.selectOptions(screen.getByLabelText('At'), '60')
    await waitFor(() => expect(asked.at(-1)).toEqual({ contract: 'straddle:2000000', step: '10000', version: '1', side: 'volatility', later: '60' }))
  })
})

describe('the tables', () => {
  it('are added at the strike nearest to the index, folded to one row with the price, and taken away', async () => {
    open()
    await screen.findByRole('table')
    await userEvent.click(screen.getByRole('button', { name: '+ Put' }))
    const put = card('20,000 put')
    expect(await put.findByRole('table')).toBeVisible()
    await userEvent.click(put.getByRole('button', { name: 'Fold' }))
    expect(put.queryByRole('table')).not.toBeInTheDocument()
    expect(put.getByText('162.40')).toBeVisible()
    expect(put.getByRole('button', { name: 'Open' })).toHaveAttribute('aria-expanded', 'false')
    await userEvent.click(put.getByRole('button', { name: 'Remove 20,000 put' }))
    expect(screen.getAllByRole('article').map((each) => each.getAttribute('aria-label'))).toEqual(['20,000 straddle'])
  })

  it('take another strike or another option, and leave what was typed for the old one behind', async () => {
    const { asked } = open()
    await screen.findByRole('table')
    await type('Price to see', '300')
    await userEvent.selectOptions(screen.getByLabelText('Strike'), '1995000')
    await userEvent.selectOptions(screen.getByLabelText('Option'), 'ce')
    await waitFor(() => expect(asked.at(-1)).toEqual({ contract: 'ce:1995000', step: '10000', version: '1' }))
    expect(screen.getByRole('article', { name: '19,950 call' })).toBeVisible()
  })

  it('follow every new picture, stay as they were set, and read nothing out of view', async () => {
    const { asked, show, seen } = open(undefined, {}, false)
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(asked).toEqual([])
    seen.show(() => true)
    await screen.findByRole('table')
    const { picture } = partProps()
    show({ picture: picture && { ...picture, version: 2 } })
    await waitFor(() => expect(asked.at(-1)?.version).toBe('2'))
  })

  it('wait for the first picture, and foretell nothing', async () => {
    open(undefined, { picture: null })
    expect(screen.getByText('The table is read with the first picture.')).toBeVisible()
    expect(document.body.textContent?.replace('not how likely it is', '')).not.toMatch(/likel|chance|probab|will /i)
  })
})
