import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { writeKept } from '../../src/pages/shell/kept'
import { partPlace } from '../../src/results/trades/TradesTab'
import { held, json } from '../pages/admin/serve'
import { CLOSED, renderAt } from '../support/routed'
import { DAY, metrics } from './fixtures'
import { RUN, positionsPage, runRoutes, tradesPage } from './serveRun'
import { openPart, openTab } from './tabs'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const REMOVED = {
  ...DAY,
  date: '2026-10-20',
  status: 'filtered',
  trades: 0,
  net_pnl_paise: 0,
  kept: false,
  removed_by: 'dte',
}
const GAP = {
  ...DAY,
  date: '2026-10-21',
  status: 'no_data',
  trades: 0,
  gross_pnl_paise: null,
  charges_paise: null,
  net_pnl_paise: null,
  max_open_profit_paise: null,
  max_open_loss_paise: null,
  max_profit_ts: null,
  max_loss_ts: null,
  dte_nearest: null,
  vix_open_x100: null,
  vix_entry_x100: null,
  first_entry_ts: null,
  kept: false,
  removed_by: null,
  gaps: 23000,
}
const LOST = { ...GAP, date: '2026-10-22', first_entry_ts: 1792467361000, dte_nearest: 1, gaps: 15668 }

const EVERY = `GET ${RUN}/positions?adjustment=base&limit=500`
const TWENTY = `GET ${RUN}/trades?adjustment=base&limit=20`

function asked(sent: { path: string }[], start: string) {
  return sent.filter(({ path }) => path.startsWith(start))
}

async function openDays(extra = {}) {
  const shown = renderAt(
    '/runs/r1',
    runRoutes({ [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days: [DAY, REMOVED, GAP] }), ...extra }),
  )
  await openPart('Days')
  return { ...shown, table: await screen.findByRole('table', { name: 'Days' }) }
}

function cells(row: HTMLElement) {
  return within(row)
    .getAllByRole('cell')
    .map((cell) => cell.textContent)
}

describe('the days tab', () => {
  it('shows no money on a day whose market data was lost, says so, and names it above the tabs', async () => {
    const days = json({ view: 'base', days: [DAY, REMOVED, GAP, LOST] })
    const { table } = await openDays({ [`GET ${RUN}/daily?adjustment=base`]: days })
    const row = within(table).getByText('2026-10-22').closest('tr') as HTMLElement
    expect(cells(row).slice(3, 9)).toEqual(['data lost', 'left out', '–', '–', '–', '–'])
    expect(within(table).getByText('2026-10-21').closest('tr')).toHaveTextContent('no data')
    expect(screen.getByRole('note', { name: 'Days left out' })).toHaveTextContent(
      'The market data of 1 day was lost before its exits could be priced, so it is left out of every figure: 2026-10-22',
    )
  })

  it('says nothing of days left out when none was lost', async () => {
    await openDays()
    expect(screen.queryByRole('note', { name: 'Days left out' })).toBeNull()
  })

  it('shows one row per day: its money, what the filters did, its extremes with their times, VIX and gaps', async () => {
    const { table } = await openDays()
    expect(
      within(table)
        .getAllByRole('columnheader')
        .map((header) => header.textContent),
    ).toEqual([
      'Date',
      'Day',
      'DTE',
      'Status',
      'View',
      'Legs',
      'Net',
      'Gross',
      'Charges',
      'Max open profit',
      'Max profit at',
      'Max open loss',
      'Max loss at',
      'VIX open',
      'VIX entry',
      'Gaps',
    ])
    const [, traded, removed, gap] = within(table).getAllByRole('row')
    expect(cells(traded)).toEqual([
      '2026-10-19',
      'mon',
      '1',
      'traded',
      'kept',
      '2',
      '₹1,734.86',
      '₹2,000.00',
      '₹265.14',
      '₹2,500.00',
      '11:36',
      '-₹900.00',
      '10:13',
      '14.12',
      '13.98',
      '0',
    ])
    expect(cells(removed)[4]).toBe('filtered out: dte')
    expect(cells(gap).slice(4, 15)).toEqual(['not run', ...Array(10).fill('–')])
    expect(cells(gap)[15]).toBe('23000')
  })

  it('gives a day never run a dash for each figure, whatever zeros its row holds, and says it was not run', async () => {
    const left = { ...GAP, status: 'axis_untrusted', max_open_profit_paise: 0, max_open_loss_paise: 0, gaps: 0 }
    const { table } = await openDays({ [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days: [left] }) })
    const [, row] = within(table).getAllByRole('row')
    const shown = cells(row)
    expect(shown[4]).toBe('not run')
    expect(shown.slice(5)).toEqual(Array(11).fill('–'))
    expect(shown).not.toContain('unknown')
  })

  it("reads each day's status in words", async () => {
    const statuses = ['traded', 'no_trade', 'filtered', 'no_data', 'axis_untrusted']
    const days = statuses.map((status, at) => ({ ...DAY, status, first_entry_ts: null, date: `2026-10-${19 + at}` }))
    const { table } = await openDays({ [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days }) })
    const [, ...rows] = within(table).getAllByRole('row')
    expect(rows.map((row) => cells(row)[3])).toEqual([
      'traded',
      'no trade',
      'filtered out',
      'no data',
      'strike axis untrusted',
    ])
  })

  it('opens a day in the replay with the run attached', async () => {
    const { table, router } = await openDays()
    await waitFor(() => expect(within(table).getAllByRole('row').length).toBeGreaterThan(1))
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY', run: 'r1' })
  })

  it("opens a day the run walked on candles from its candles, and a per-second day from the archive, by the day's own row", async () => {
    const candleDay = { ...DAY, date: '2026-10-20', data_source: 'candles' as const }
    const secondDay = { ...DAY, date: '2026-10-21', data_source: 'store' as const }
    for (const [day, search] of [
      [candleDay, { date: '2026-10-20', underlying: 'NIFTY', run: 'r1', source: 'candles' }],
      [secondDay, { date: '2026-10-21', underlying: 'NIFTY', run: 'r1' }],
    ] as const) {
      const { table, router, view } = await openDays({ [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days: [day] }) })
      await userEvent.click(await within(table).findByRole('cell', { name: day.date }))
      await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
      expect(router.state.location.search).toEqual(search)
      view.unmount()
    }
  })

  it('with the hold off, opens a day with the run attached while the session is open', async () => {
    const { table, router } = await openDays({
      'GET /api/v1/market/status': json({ ...CLOSED, session_open: true, closes_ts: 1792403400000 }),
    })
    expect(await screen.findByText('A click opens the day in the replay, with the strategy attached.')).toBeInTheDocument()
    await waitFor(() => expect(within(table).getAllByRole('row').length).toBeGreaterThan(1))
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY', run: 'r1' })
  })

  it('with the hold on, opens a day without the strategy while the session is open, and says so', async () => {
    const { table, router } = await openDays({
      'GET /api/v1/market/status': json({
        ...CLOSED,
        session_open: true,
        hold_on: true,
        work_held: true,
        closes_ts: 1792403400000,
      }),
    })
    expect(await screen.findByText('While the session is open a day opens without the strategy.')).toBeInTheDocument()
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY' })
  })

  it('opens a day clicked before its underlying is read once the read arrives', async () => {
    let answer: (trades: Response) => void = () => undefined
    const { table, router } = await openDays({
      [EVERY]: json({ error: { code: 'refused', message: 'no' } }, 403),
      [TWENTY]: (() => new Promise((done) => (answer = done))) as never,
    })
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    expect(router.state.location.pathname).toBe('/runs/r1')
    answer(tradesPage('base', 1)(undefined))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY', run: 'r1' })
  })

  it('takes the underlying from the trades the page has read, and asks for no more', async () => {
    const { table, router, sent } = await openDays()
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY', run: 'r1' })
    expect(asked(sent, `${RUN}/trades?`)).toEqual([])
  })

  it('waits for the trades still being read rather than asking for others', async () => {
    const trades = held()
    const { table, router, sent } = await openDays({ [EVERY]: trades.route as never })
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    expect(router.state.location.pathname).toBe('/runs/r1')
    trades.answer(await positionsPage('base', 1)(undefined).json())
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY', run: 'r1' })
    expect(asked(sent, `${RUN}/trades?`)).toEqual([])
  })

  it('asks for a few trades in a run whose list the page has not read', async () => {
    writeKept(partPlace('r1'), 'days')
    const many = json({ view: 'base', metrics: metrics(1, 501) })
    const { router, sent } = renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: many }))
    await openTab('Trades')
    const table = await screen.findByRole('table', { name: 'Days' })
    await waitFor(() => expect(asked(sent, `${RUN}/trades?`)).toHaveLength(1))
    expect(sent.map(({ path }) => path)).not.toContain(EVERY.slice('GET '.length))
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY', run: 'r1' })
  })

  it('opens a day with no underlying when no trade names one', async () => {
    const { table, router, sent } = await openDays({ [EVERY]: positionsPage('base', 0, []) })
    await waitFor(() => expect(asked(sent, `${RUN}/positions?`)).not.toHaveLength(0))
    await userEvent.click(within(table).getByRole('cell', { name: '2026-10-19' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', run: 'r1' })
  })
})
