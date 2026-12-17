import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { ATM, at } from '../replay/fixtures'
import { EXPIRY, bookOf, filled, leg, orderKeys, orders, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const BOUGHT = leg({ side: 'buy', entry_ts: at(0), entry_paise: 10_170, ltp_paise: 10_170, mtm_paise: 0 })
const SOLD = leg({ id: 1, side: 'sell', lots: 2, entered_lots: 2, quantity: 130, entry_ts: at(60), ltp_paise: 9_000, mtm_paise: 152_100 })
const SOLD_OUT = leg({
  ...SOLD,
  lots: 0,
  quantity: 0,
  ltp_paise: 9_000,
  mtm_paise: 0,
  exits: [{ ts: at(120), lots: 2, quantity: 130, price_paise: 9_000, realised_paise: 152_100 }],
  realised_paise: 152_100,
})

function legsTable() {
  return screen.getByRole('table', { name: 'Legs' })
}

async function showPositions() {
  await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

describe('the simulator book', () => {
  it('sends one key for a click made twice while the order is on its way, and a new key for a later order', async () => {
    const waiting: ((value: unknown) => void)[] = []
    const later = () => new Promise<Response>((resolve) => waiting.push((value) => resolve(Response.json(value))))
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays/r1/orders': later as never }))
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    const buy = within(chain).getByRole('button', { name: 'Buy 25,000 CE' })
    await userEvent.dblClick(buy)
    await waitFor(() => expect(orderKeys(sent)).toHaveLength(2))
    const [first, second] = orderKeys(sent)
    expect(first).toMatch(UUID)
    expect(second).toBe(first)
    waiting.forEach((answer) => answer(filled(bookOf(0, [BOUGHT]))))
    await showPositions()
    await within(legsTable()).findByRole('row', { name: /25,000 CE/ })
    await userEvent.click(screen.getByRole('tab', { name: 'Option Chain' }))
    await userEvent.click(within(await screen.findByRole('table', { name: 'Option chain' })).getByRole('button', { name: 'Buy 25,000 PE' }))
    await waitFor(() => expect(orderKeys(sent)).toHaveLength(3))
    expect(orderKeys(sent)[2]).toMatch(UUID)
    expect(orderKeys(sent)[2]).not.toBe(first)
  })

  it('buys a strike at the second shown, and lists the leg with its entry in Positions', async () => {
    const routes = simRoutes({ 'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, [BOUGHT]))) })
    const { sent } = await simulate(routes)
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    await userEvent.click(within(chain).getByRole('button', { name: 'Buy 25,000 CE' }))
    await waitFor(() =>
      expect(orders(sent)).toEqual([{ instrument: { kind: 'CE', expiry: EXPIRY, strike_paise: ATM }, side: 'buy', lots: 1, ts: at(0) }]),
    )
    await showPositions()
    const row = within(legsTable()).getByRole('row', { name: /25,000 CE/ })
    expect(row).toHaveTextContent('Buy')
    expect(row).toHaveTextContent('₹101.70')
    expect(row).toHaveTextContent('09:15:00')
  })

  it('names the age of the price an order filled at', async () => {
    const old = filled(bookOf(0, [BOUGHT]), { price_ts: at(0) - 2_000, price_age_seconds: 2 })
    await simulate(simRoutes({ 'POST /api/v1/replays/r1/orders': json(old) }))
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    await userEvent.click(within(chain).getByRole('button', { name: 'Buy 25,000 CE' }))
    expect(await screen.findByRole('status', { name: 'The last fill' })).toHaveTextContent(
      'Bought 1 lot of NIFTY 25,000 CE 2026-11-03 at ₹101.70, its last price at 09:14:58, 2 s before the order at 09:15:00',
    )
  })

  it('warns beside the fill when its price is more than 5 s old, and fills all the same', async () => {
    const words = 'the price is 30 s old, from 09:14:30, more than 5 s before the order'
    const old = filled(bookOf(0, [BOUGHT]), { price_ts: at(0) - 30_000, price_age_seconds: 30, price_warning: words })
    await simulate(simRoutes({ 'POST /api/v1/replays/r1/orders': json(old) }))
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    await userEvent.click(within(chain).getByRole('button', { name: 'Buy 25,000 CE' }))
    expect(await screen.findByRole('status', { name: 'The last fill' })).toHaveTextContent('at ₹101.70, its last price at 09:14:30, 30 s before the order at 09:15:00')
    expect(screen.getByRole('note', { name: 'The fill’s price age' })).toHaveTextContent(`Warning: ${words}`)
    await showPositions()
    expect(within(legsTable()).getByRole('row', { name: /25,000 CE/ })).toHaveTextContent('₹101.70')
  })

  it('warns of no price age when the price is 5 s old or newer', async () => {
    const recent = filled(bookOf(0, [BOUGHT]), { price_ts: at(0) - 5_000, price_age_seconds: 5 })
    await simulate(simRoutes({ 'POST /api/v1/replays/r1/orders': json(recent) }))
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    await userEvent.click(within(chain).getByRole('button', { name: 'Buy 25,000 CE' }))
    await screen.findByRole('status', { name: 'The last fill' })
    expect(screen.queryByRole('note', { name: 'The fill’s price age' })).not.toBeInTheDocument()
  })

  it('says an order filled at a price of its own second', async () => {
    await simulate(simRoutes({ 'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, [BOUGHT]))) }))
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    await userEvent.click(within(chain).getByRole('button', { name: 'Buy 25,000 CE' }))
    expect(await screen.findByRole('status', { name: 'The last fill' })).toHaveTextContent('at ₹101.70, its last price at 09:15:00, the order’s own second')
  })

  it('sells as many lots as the strike asks for', async () => {
    const routes = simRoutes({ 'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, [SOLD]))) })
    const { sent } = await simulate(routes)
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    const lots = within(chain).getByRole('spinbutton', { name: 'Lots of 25,000 PE' })
    await userEvent.clear(lots)
    await userEvent.type(lots, '3')
    await userEvent.click(within(chain).getByRole('button', { name: 'Sell 25,000 PE' }))
    await waitFor(() =>
      expect(orders(sent)).toEqual([{ instrument: { kind: 'PE', expiry: EXPIRY, strike_paise: ATM }, side: 'sell', lots: 3, ts: at(0) }]),
    )
  })

  it('says why an order was refused, in the server words', async () => {
    const refused = json({ error: { code: 'order_refused', message: 'no last price for NIFTY 25,000 CE at 09:15:00' } }, 422)
    await simulate(simRoutes({ 'POST /api/v1/replays/r1/orders': refused }))
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    await userEvent.click(within(chain).getByRole('button', { name: 'Buy 25,000 CE' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('no last price for NIFTY 25,000 CE at 09:15:00')
  })

  it('exits a leg on the other side for its open lots, and moves its MTM to Realised', async () => {
    const closedBook = bookOf(120, [SOLD_OUT], { realised_paise: 152_100, unrealised_paise: 0, total_paise: 152_100 })
    const routes = simRoutes({ 'POST /api/v1/replays/r1/orders': json(filled(closedBook, { side: 'buy', lots: 2 })) })
    const { sent } = await simulate(routes, simState(120, bookOf(120, [SOLD])))
    await showPositions()
    expect(screen.getByRole('group', { name: 'Unrealised' })).toHaveTextContent('₹1,521.00')
    expect(screen.getByRole('group', { name: 'Realised' })).toHaveTextContent('₹0.00')
    await userEvent.click(within(legsTable()).getByRole('button', { name: 'Exit leg 1' }))
    await waitFor(() =>
      expect(orders(sent)).toEqual([{ instrument: { kind: 'CE', expiry: EXPIRY, strike_paise: ATM }, side: 'buy', lots: 2, ts: at(120) }]),
    )
    await waitFor(() => expect(screen.getByRole('group', { name: 'Realised' })).toHaveTextContent('₹1,521.00'))
    expect(screen.getByRole('group', { name: 'Unrealised' })).toHaveTextContent('₹0.00')
    expect(screen.getByRole('group', { name: 'Total' })).toHaveTextContent('₹1,521.00')
    expect(within(legsTable()).queryByRole('button', { name: 'Exit leg 1' })).not.toBeInTheDocument()
    expect(within(legsTable()).getByRole('row', { name: /25,000 CE/ })).toHaveTextContent('Closed')
  })

  it('reads the book from the stream, an unknown price kept unknown', async () => {
    const unpriced = leg({ ltp_paise: null, mtm_paise: null })
    const { send } = await simulate()
    send(['state', simState(60, bookOf(60, [unpriced], { unrealised_paise: null, total_paise: null }))])
    await showPositions()
    expect(within(legsTable()).getByRole('row', { name: /25,000 CE/ })).toHaveTextContent('unknown')
    expect(screen.getByRole('group', { name: 'Unrealised' })).toHaveTextContent('unknown')
    expect(screen.getByRole('group', { name: 'Total' })).toHaveTextContent('unknown')
  })

  it('keeps an include switch on each leg, all included at first', async () => {
    await simulate(simRoutes(), simState(60, bookOf(60, [SOLD])))
    await showPositions()
    const include = within(legsTable()).getByRole('checkbox', { name: 'Include leg 1 in the payoff' })
    expect(include).toBeChecked()
    await userEvent.click(include)
    expect(include).not.toBeChecked()
  })
})
