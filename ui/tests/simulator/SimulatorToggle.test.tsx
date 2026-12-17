import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { BookLeg } from '../../src/api/types/book'
import { type Sent, json } from '../pages/admin/serve'
import { ATM, at } from '../replay/fixtures'
import { EXPIRY, WITH_FUTURE, bookOf, emptyBook, filled, held, leg, orders, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const ATM_PE = `OPT:NFO:NIFTY:${EXPIRY}:${ATM}:PE`
const FUTURE_KEY = 'FUT:NFO:NIFTY:2026-11-24'
const CALL = { kind: 'CE', expiry: EXPIRY, strike_paise: ATM } as const
const PUT = { kind: 'PE', expiry: EXPIRY, strike_paise: ATM } as const
const THE_FUTURE = { kind: 'FUT', expiry: '2026-11-24' } as const

const BOUGHT_CALL = leg({ side: 'buy', entry_ts: at(0), ltp_paise: 10_170, mtm_paise: 0 })
const SOLD_PUT = leg({
  instrument: { key: ATM_PE, underlying: 'NIFTY', kind: 'PE', expiry: EXPIRY, strike_paise: ATM },
  key: ATM_PE,
  side: 'sell',
  entry_ts: at(0),
  entry_paise: 9_870,
  ltp_paise: 9_870,
  mtm_paise: 0,
})
const BOUGHT_FUTURE = leg({
  instrument: { key: FUTURE_KEY, underlying: 'NIFTY', kind: 'FUT', expiry: '2026-11-24', strike_paise: null },
  key: FUTURE_KEY,
  side: 'buy',
  entry_ts: at(0),
})
const SOLD_FUTURE = leg({ ...BOUGHT_FUTURE, side: 'sell' })

const UNDO_FIRST = '/api/v1/replays/r1/legs/1'
const UNDO_SECOND = '/api/v1/replays/r1/legs/2'

function undone(sent: Sent[]) {
  return sent.filter((each) => each.method === 'DELETE' && each.path.includes('/legs/')).map((each) => each.path)
}

function asked(sent: Sent[]) {
  return sent.filter((each) => each.path.includes('/legs/') || each.path.endsWith('/orders')).map((each) => each.method)
}

function answering(open: BookLeg) {
  return simRoutes({
    ...WITH_FUTURE,
    'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, [open]), { side: open.side })),
    [`DELETE ${UNDO_FIRST}`]: json(emptyBook(0)),
  })
}

async function chainButton(name: string) {
  return within(await screen.findByRole('table', { name: 'Option chain' })).getByRole('button', { name })
}

async function futureButton(name: string) {
  return within(screen.getByRole('group', { name: 'The underlying' })).findByRole('button', { name })
}

async function pressedTwice(find: () => Promise<HTMLElement>, other: () => Promise<HTMLElement>) {
  expect(await find()).toHaveAttribute('aria-pressed', 'false')
  await userEvent.click(await find())
  await waitFor(async () => expect(await find()).toHaveAttribute('aria-pressed', 'true'))
  expect(await other()).toHaveAttribute('aria-pressed', 'false')
  await userEvent.click(await find())
  await waitFor(async () => expect(await find()).toHaveAttribute('aria-pressed', 'false'))
}

async function emptyInPositions() {
  await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
  expect(await screen.findByText('No leg placed yet')).toBeInTheDocument()
  expect(screen.queryByRole('table', { name: 'Legs' })).not.toBeInTheDocument()
}

describe('the chain’s B and S', () => {
  it('fills B while the strike’s bought leg is open, and pressing it again undoes the leg, leaving the book empty', async () => {
    const { sent } = await simulate(answering(BOUGHT_CALL))
    await pressedTwice(() => chainButton('Buy 25,000 CE'), () => chainButton('Sell 25,000 CE'))
    expect(orders(sent)).toEqual([{ instrument: CALL, side: 'buy', lots: 1, ts: at(0) }])
    expect(undone(sent)).toEqual([UNDO_FIRST])
    await emptyInPositions()
  })

  it('fills S while the strike’s sold leg is open, and pressing it again undoes the leg', async () => {
    const { sent } = await simulate(answering(SOLD_PUT))
    await pressedTwice(() => chainButton('Sell 25,000 PE'), () => chainButton('Buy 25,000 PE'))
    expect(orders(sent)).toEqual([{ instrument: PUT, side: 'sell', lots: 1, ts: at(0) }])
    expect(undone(sent)).toEqual([UNDO_FIRST])
    await emptyInPositions()
  })

  it('undoes the bought leg and then sells, when S is pressed while B is held', async () => {
    const sold = leg({ id: 2, side: 'sell', entry_ts: at(0) })
    const routes = simRoutes({ [`DELETE ${UNDO_FIRST}`]: json(emptyBook(0)), 'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, [sold]), { side: 'sell', opened_leg: 2 })) })
    const { sent } = await simulate(routes, simState(0, bookOf(0, [BOUGHT_CALL])))
    expect(await chainButton('Buy 25,000 CE')).toHaveAttribute('aria-pressed', 'true')
    await userEvent.click(await chainButton('Sell 25,000 CE'))
    await waitFor(() => expect(orders(sent)).toEqual([{ instrument: CALL, side: 'sell', lots: 1, ts: at(0) }]))
    expect(asked(sent)).toEqual(['DELETE', 'POST'])
    await waitFor(async () => expect(await chainButton('Sell 25,000 CE')).toHaveAttribute('aria-pressed', 'true'))
    expect(await chainButton('Buy 25,000 CE')).toHaveAttribute('aria-pressed', 'false')
  })

  it('undoes every open leg on the side, whatever the lots box holds, and places nothing', async () => {
    const second = leg({ ...BOUGHT_CALL, id: 2, lots: 2, entered_lots: 2, quantity: 130 })
    const routes = simRoutes({ [`DELETE ${UNDO_FIRST}`]: json(bookOf(0, [second])), [`DELETE ${UNDO_SECOND}`]: json(emptyBook(0)) })
    const { sent } = await simulate(routes, simState(0, bookOf(0, [BOUGHT_CALL, second])))
    const lots = within(await screen.findByRole('table', { name: 'Option chain' })).getByRole('spinbutton', { name: 'Lots of 25,000 CE' })
    await userEvent.clear(lots)
    await userEvent.click(await chainButton('Buy 25,000 CE'))
    await waitFor(() => expect(undone(sent)).toEqual([UNDO_FIRST, UNDO_SECOND]))
    await waitFor(async () => expect(await chainButton('Buy 25,000 CE')).toHaveAttribute('aria-pressed', 'false'))
    expect(orders(sent)).toEqual([])
  })

  it('sends one undo for a filled B pressed twice while its undo is on its way', async () => {
    const holder = held()
    const { sent } = await simulate(simRoutes({ [`DELETE ${UNDO_FIRST}`]: holder.later }), simState(0, bookOf(0, [BOUGHT_CALL])))
    await userEvent.dblClick(await chainButton('Buy 25,000 CE'))
    await waitFor(() => expect(undone(sent)).toEqual([UNDO_FIRST]))
    holder.answer(emptyBook(0))
    await waitFor(async () => expect(await chainButton('Buy 25,000 CE')).toHaveAttribute('aria-pressed', 'false'))
    expect(undone(sent)).toEqual([UNDO_FIRST])
  })

  it('says why an undo was refused, in the server words, and places nothing after it', async () => {
    const words = 'leg 1 has an exit at 10:30:00, so it cannot be undone'
    const refused = json({ error: { code: 'book_refused', message: words } }, 422)
    const { sent } = await simulate(simRoutes({ [`DELETE ${UNDO_FIRST}`]: refused }), simState(0, bookOf(0, [BOUGHT_CALL])))
    await userEvent.click(await chainButton('Sell 25,000 CE'))
    expect(await within(screen.getByRole('region', { name: 'Chain and positions' })).findByRole('alert')).toHaveTextContent(words)
    expect(orders(sent)).toEqual([])
  })
})

describe('the near future’s B and S', () => {
  it('fills B while the future bought is open, and pressing it again undoes it', async () => {
    const { sent } = await simulate(answering(BOUGHT_FUTURE))
    await pressedTwice(() => futureButton('Buy the 2026-11-24 future'), () => futureButton('Sell the 2026-11-24 future'))
    expect(orders(sent)).toEqual([{ instrument: THE_FUTURE, side: 'buy', lots: 1, ts: at(0) }])
    expect(undone(sent)).toEqual([UNDO_FIRST])
  })

  it('fills S while the future sold is open, and pressing it again undoes it', async () => {
    const { sent } = await simulate(answering(SOLD_FUTURE))
    await pressedTwice(() => futureButton('Sell the 2026-11-24 future'), () => futureButton('Buy the 2026-11-24 future'))
    expect(orders(sent)).toEqual([{ instrument: THE_FUTURE, side: 'sell', lots: 1, ts: at(0) }])
    expect(undone(sent)).toEqual([UNDO_FIRST])
  })
})
