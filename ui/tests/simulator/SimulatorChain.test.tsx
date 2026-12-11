import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { FUTURE, GRID, T0, at } from '../replay/fixtures'
import { DAY, futuresPath } from '../replay/page'
import { bookOf, chainAt, chainPath, filled, leg, orders, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const FUTURE_SERIES = `/api/v1/market/series?security_id=9&date=${DAY}&fields=ltp&from_ts=${T0}&to_ts=${GRID.last_ts + 999}`
const WITH_FUTURE = {
  [`GET ${futuresPath('NIFTY')}`]: json({ items: [FUTURE], next_cursor: null, total: 1 }),
  [`GET ${FUTURE_SERIES}`]: json({ rows: [0, 30, 90].map((seconds) => ({ ts: at(seconds), ltp: 2_512_000 + seconds * 100 })), gaps: [] }),
}

function underlying() {
  return screen.getByRole('group', { name: 'The underlying' })
}

describe('the simulator option chain', () => {
  it('names the underlying with its spot and its change since the open', async () => {
    const { send } = await simulate()
    send(['state', simState(120)])
    await waitFor(() => expect(underlying()).toHaveTextContent('₹25,001.20'))
    expect(underlying()).toHaveTextContent('NIFTY')
    expect(underlying()).toHaveTextContent('+₹1.20 since the open')
  })

  it('names the near future and its price at the second, never one read after it', async () => {
    const { send } = await simulate(simRoutes(WITH_FUTURE))
    send(['state', simState(60)])
    await waitFor(() => expect(underlying()).toHaveTextContent('Future 2026-11-24 ₹25,150.00'))
  })

  it('says when no future is listed for the day', async () => {
    await simulate()
    await waitFor(() => expect(underlying()).toHaveTextContent('No future is listed for this day'))
  })

  it('buys the near future by its expiry', async () => {
    const future = leg({ instrument: { kind: 'FUT', expiry: '2026-11-24', strike_paise: null }, side: 'buy' })
    const routes = simRoutes({ ...WITH_FUTURE, 'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, [future]))) })
    const { sent } = await simulate(routes)
    await userEvent.click(await within(underlying()).findByRole('button', { name: 'Buy the 2026-11-24 future' }))
    await waitFor(() => expect(orders(sent)).toEqual([{ instrument: { kind: 'FUT', expiry: '2026-11-24' }, side: 'buy', lots: 1 }]))
  })

  it('shows the expiry as a tab with its days to expiry, and the synthetic future at the ATM', async () => {
    await simulate()
    const expiries = screen.getByRole('tablist', { name: 'Expiries' })
    expect(within(expiries).getByRole('tab', { name: '2026-11-03 · 5 DTE' })).toHaveAttribute('aria-selected', 'true')
    expect(await screen.findByRole('group', { name: 'Synthetic future' })).toHaveTextContent('₹25,003.00')
  })

  it('says the synthetic future is unknown when the ATM call has no last price', async () => {
    const unpriced = chainAt(0)
    unpriced.strikes[1] = { ...unpriced.strikes[1], ce: { ...unpriced.strikes[1].ce!, ltp_paise: null } }
    await simulate(simRoutes({ [`GET ${chainPath(T0)}`]: json(unpriced) }))
    expect(await screen.findByRole('group', { name: 'Synthetic future' })).toHaveTextContent('unknown')
  })

  it('says a day with no chain file has no chain to trade', async () => {
    const opened = { replay_id: 'r1', grid: { ...GRID, step_seconds: 60 }, chain: null, source: 'candles', candles: { files: [], refused_frames: {}, no_chain: 'no chain file for this day' } }
    await simulate(simRoutes({ 'POST /api/v1/replays': json(opened, 201) }))
    expect(await screen.findByText('No chain file for this day.')).toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Option chain' })).not.toBeInTheDocument()
  })
})
