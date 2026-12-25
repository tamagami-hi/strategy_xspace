import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { ATM, GRID, T0, at } from '../replay/fixtures'
import { dayOf, rising, seriesPath } from '../replay/page'
import { WITH_FUTURE, bookOf, chainAt, chainPath, filled, leg, orders, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

function underlying() {
  return screen.getByRole('group', { name: 'The underlying' })
}

describe('the simulator option chain', () => {
  it('names the underlying with its spot and its change since the day’s first spot, at 09:15', async () => {
    const { send } = await simulate()
    send(['state', simState(120)])
    await waitFor(() => expect(underlying()).toHaveTextContent('₹25,001.20'))
    expect(underlying()).toHaveTextContent('NIFTY')
    expect(underlying()).toHaveTextContent('+₹1.20 since 09:15')
    expect(underlying()).not.toHaveTextContent('since the open')
  })

  it('names the second of the first spot the day holds when it is not the open', async () => {
    const late = [...Array.from({ length: 100 }, () => null), ...rising(300, ATM + 100)]
    const { send } = await simulate(simRoutes({ [`GET ${seriesPath('spot')}`]: json(dayOf(late)) }))
    send(['state', simState(120)])
    await waitFor(() => expect(underlying()).toHaveTextContent('since 09:16:40'))
    expect(underlying()).toHaveTextContent('+₹0.20 since 09:16:40')
  })

  it('names the near future and its price at the second, never one read after it', async () => {
    const { send } = await simulate(simRoutes(WITH_FUTURE))
    send(['state', simState(60)])
    await waitFor(() => expect(underlying()).toHaveTextContent('Future 2026-11-24 ₹25,150.00'))
  })

  it('prices a candle day’s near future at the minute close the replay has reached, read from the replay as its chart is', async () => {
    const minutes = Array.from({ length: 5 }, (_, minute) => (minute + 1) * 60)
    const answer = { from_ts: T0, after: minutes, value: minutes.map((_, minute) => 2_510_000 + minute * 100), source: 'candles', step_seconds: 60 }
    const candles = { files: [], refused_frames: {}, no_chain: null, futures: [{ expiry: '2026-11-24', symbol: 'NSE:NIFTY26NOVFUT' }], no_futures: null }
    const opened = { replay_id: 'r1', grid: { ...GRID, step_seconds: 60 }, chain: { expiry: '2026-11-03', strikes: [] }, source: 'candles', candles }
    const { send, sent } = await simulate(
      simRoutes({ 'POST /api/v1/replays': json(opened, 201), 'GET /api/v1/replays/r1/series?of=future&expiry=2026-11-24': json(answer) }),
    )
    send(['state', simState(150)])
    await waitFor(() => expect(underlying()).toHaveTextContent('Future 2026-11-24 ₹25,101.00'))
    expect(underlying()).not.toHaveTextContent('priced when ordered')
    expect(sent.filter((each) => each.path.includes('/market/series'))).toEqual([])
  })

  it('names why a candle day has no future to price', async () => {
    const why = 'no futures file for this day: 1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst'
    const candles = { files: [], refused_frames: {}, no_chain: null, futures: [], no_futures: why }
    const opened = { replay_id: 'r1', grid: { ...GRID, step_seconds: 60 }, chain: { expiry: '2026-11-03', strikes: [] }, source: 'candles', candles }
    await simulate(simRoutes({ 'POST /api/v1/replays': json(opened, 201) }))
    await waitFor(() => expect(underlying()).toHaveTextContent(`No future: ${why}`))
  })

  it('says why a stock day’s spot is unknown when the day has no cash candle (SRC-17)', async () => {
    const candles = { files: [], refused_frames: {}, no_chain: null, no_spot: 'no cash candle that day', futures: [], no_futures: null }
    const opened = { replay_id: 'r1', grid: { ...GRID, step_seconds: 60 }, chain: null, source: 'candles', candles }
    const { send } = await simulate(simRoutes({ 'POST /api/v1/replays': json(opened, 201) }))
    send(['state', simState(60, undefined, { spot_paise: null })])
    await waitFor(() => expect(underlying()).toHaveTextContent('Spot unknown: no cash candle that day'))
    expect(underlying()).not.toHaveTextContent(/since|holds no spot/)
  })

  it('says on which scale a stock’s share stands before a split (ENG-28)', async () => {
    const words = "TECHM's share prices are put back as traded: × 2, before its 1:1 bonus of 2026-11-30"
    const candles = { files: [], refused_frames: {}, no_chain: null, futures: [], no_futures: null, share_prices: words }
    const opened = { replay_id: 'r1', grid: { ...GRID, step_seconds: 60 }, chain: null, source: 'candles', candles }
    await simulate(simRoutes({ 'POST /api/v1/replays': json(opened, 201) }))
    await waitFor(() => expect(underlying()).toHaveTextContent(words))
  })

  it('says when no future is listed for the day', async () => {
    await simulate()
    await waitFor(() => expect(underlying()).toHaveTextContent('No future is listed for this day'))
  })

  it('buys the near future by its expiry', async () => {
    const future = leg({
      instrument: { key: 'FUT:NFO:NIFTY:2026-11-24', underlying: 'NIFTY', kind: 'FUT', expiry: '2026-11-24', strike_paise: null },
      key: 'FUT:NFO:NIFTY:2026-11-24',
      side: 'buy',
    })
    const routes = simRoutes({ ...WITH_FUTURE, 'POST /api/v1/replays/r1/orders': json(filled(bookOf(0, [future]))) })
    const { sent } = await simulate(routes)
    await userEvent.click(await within(underlying()).findByRole('button', { name: 'Buy the 2026-11-24 future' }))
    await waitFor(() => expect(orders(sent)).toEqual([{ instrument: { kind: 'FUT', expiry: '2026-11-24' }, side: 'buy', lots: 1, ts: at(0) }]))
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

  it('names a whole strike without its paise, so the chain’s columns fit beside each other', async () => {
    await simulate()
    const chain = await screen.findByRole('table', { name: 'Option chain' })
    expect(within(chain).getByRole('rowheader', { name: /^₹25,000( |$)/ })).toHaveAttribute('scope', 'row')
    expect(within(chain).getByRole('rowheader', { name: /^₹24,950( |$)/ })).toHaveAttribute('scope', 'row')
    expect(within(chain).queryByText(/₹25,000\.00/)).not.toBeInTheDocument()
  })

  it('says a day with no chain file has no chain to trade', async () => {
    const opened = { replay_id: 'r1', grid: { ...GRID, step_seconds: 60 }, chain: null, source: 'candles', candles: { files: [], refused_frames: {}, no_chain: 'no chain file for this day' } }
    await simulate(simRoutes({ 'POST /api/v1/replays': json(opened, 201) }))
    expect(await screen.findByText('No chain file for this day.')).toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Option chain' })).not.toBeInTheDocument()
  })
})
