import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { BookLeg, OrderAsked } from '../../src/api/types/book'
import { json } from '../pages/admin/serve'
import { ATM, at } from '../replay/fixtures'
import { EXPIRY, WITH_FUTURE, bookOf, filled, leg, orders, simRoutes, simState, simulate } from './page'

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

function closed(open: BookLeg): BookLeg {
  return { ...open, lots: 0, quantity: 0, mtm_paise: 0, exits: [{ ts: at(0), lots: open.lots, quantity: open.quantity, price_paise: open.entry_paise, realised_paise: 0 }] }
}

function answering(open: BookLeg) {
  return simRoutes({
    ...WITH_FUTURE,
    'POST /api/v1/replays/r1/orders': (body) => {
      const opening = (body as OrderAsked).side === open.side
      return json(filled(bookOf(0, [opening ? open : closed(open)]), { side: (body as OrderAsked).side, opened_leg: opening ? 1 : null }))(body)
    },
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

async function closedInPositions() {
  await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
  const legs = screen.getByRole('table', { name: 'Legs' })
  expect(within(legs).getAllByRole('row')).toHaveLength(2)
  expect(within(legs).queryByRole('button', { name: 'Exit leg 1' })).not.toBeInTheDocument()
  expect(within(legs).getByText('Closed')).toBeInTheDocument()
}

describe('the chain’s B and S', () => {
  it('fills B while the strike’s bought leg is open, and pressing it again sells that leg’s lots back', async () => {
    const { sent } = await simulate(answering(BOUGHT_CALL))
    await pressedTwice(() => chainButton('Buy 25,000 CE'), () => chainButton('Sell 25,000 CE'))
    expect(orders(sent)).toEqual([
      { instrument: CALL, side: 'buy', lots: 1, ts: at(0) },
      { instrument: CALL, side: 'sell', lots: 1, ts: at(0) },
    ])
    await closedInPositions()
  })

  it('fills S while the strike’s sold leg is open, and pressing it again buys that leg’s lots back', async () => {
    const { sent } = await simulate(answering(SOLD_PUT))
    await pressedTwice(() => chainButton('Sell 25,000 PE'), () => chainButton('Buy 25,000 PE'))
    expect(orders(sent)).toEqual([
      { instrument: PUT, side: 'sell', lots: 1, ts: at(0) },
      { instrument: PUT, side: 'buy', lots: 1, ts: at(0) },
    ])
    await closedInPositions()
  })

  it('cancels every open lot on the side in one order, whatever the lots box holds', async () => {
    const twice = [BOUGHT_CALL, leg({ ...BOUGHT_CALL, id: 2, lots: 2, entered_lots: 2, quantity: 130 })]
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, twice.map(closed)))) }), simState(0, bookOf(0, twice)))
    expect(await chainButton('Buy 25,000 CE')).toHaveAttribute('aria-pressed', 'true')
    const lots = within(screen.getByRole('table', { name: 'Option chain' })).getByRole('spinbutton', { name: 'Lots of 25,000 CE' })
    await userEvent.clear(lots)
    await userEvent.click(await chainButton('Buy 25,000 CE'))
    await waitFor(() => expect(orders(sent)).toEqual([{ instrument: CALL, side: 'sell', lots: 3, ts: at(0) }]))
  })
})

describe('the near future’s B and S', () => {
  it('fills B while the future bought is open, and pressing it again sells it back', async () => {
    const { sent } = await simulate(answering(BOUGHT_FUTURE))
    await pressedTwice(() => futureButton('Buy the 2026-11-24 future'), () => futureButton('Sell the 2026-11-24 future'))
    expect(orders(sent)).toEqual([
      { instrument: THE_FUTURE, side: 'buy', lots: 1, ts: at(0) },
      { instrument: THE_FUTURE, side: 'sell', lots: 1, ts: at(0) },
    ])
  })

  it('fills S while the future sold is open, and pressing it again buys it back', async () => {
    const { sent } = await simulate(answering(SOLD_FUTURE))
    await pressedTwice(() => futureButton('Sell the 2026-11-24 future'), () => futureButton('Buy the 2026-11-24 future'))
    expect(orders(sent)).toEqual([
      { instrument: THE_FUTURE, side: 'sell', lots: 1, ts: at(0) },
      { instrument: THE_FUTURE, side: 'buy', lots: 1, ts: at(0) },
    ])
  })
})
