import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { NO_TRADE_FILTERS, tradesQuery } from '../../src/api/queries/results'
import { dayFilters, whyOf } from '../../src/results/tradeFilters'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CALL_KEY, DAY, DETAIL, TRADE, metrics } from './fixtures'
import { RUN, runRoutes, tradesPage } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

async function openTrades(extra = {}) {
  const shown = renderAt('/runs/r1', runRoutes(extra))
  await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
  const region = await screen.findByRole('region', { name: 'Trades' })
  await userEvent.click(within(region).getByRole('button', { name: 'Filter' }))
  return { ...shown, region }
}

function asked(sent: { path: string }[], query: string) {
  return sent.map((each) => each.path).includes(`${RUN}/trades?${query}`)
}

describe('the trades tab', () => {
  it("builds the query from every filter, in the route's words", () => {
    const query = tradesQuery(
      'a1',
      {
        dte: [4, 0],
        moreDte: '9, 12',
        weekdays: ['tue'],
        month: '2026-09',
        leg: '2',
        exitReason: 'stop_loss',
        result: 'loss',
        from: '2026-09-02',
        to: '2026-09-20',
      },
      'b2Zmc2V0LjE',
    )
    expect(query).toBe(
      'adjustment=a1&dte=0,4,9,12&weekday=tue&month=2026-09&date_from=2026-09-02&date_to=2026-09-20&leg=1' +
        '&exit_reason=stop_loss&result=loss&limit=500&cursor=b2Zmc2V0LjE',
    )
    expect(tradesQuery('base', NO_TRADE_FILTERS, null)).toBe('adjustment=base&limit=500')
    expect(tradesQuery('base', NO_TRADE_FILTERS, null, 20)).toBe('adjustment=base&limit=20')
  })

  it('filters by DTE and weekday through the query, and says how many trades it keeps', async () => {
    const page = tradesPage('base', 0)
    const { sent, region } = await openTrades({
      [`GET ${RUN}/trades?adjustment=base&dte=0&limit=500`]: page,
      [`GET ${RUN}/trades?adjustment=base&dte=0&weekday=mon&limit=500`]: page,
    })
    await userEvent.click(within(within(region).getByRole('group', { name: 'DTE' })).getByLabelText('0'))
    await userEvent.click(within(within(region).getByRole('group', { name: 'Weekday' })).getByLabelText('mon'))
    await waitFor(() => expect(asked(sent, 'adjustment=base&dte=0&weekday=mon&limit=500')).toBe(true))
    expect(await within(region).findByText(/The filter keeps 1 trade/)).toBeInTheDocument()
  })

  it('lists the legs of a position left out apart from the trades it counts', async () => {
    const left = { ...TRADE, trade_id: 9, exit_ts: null, exit_price_paise: null, gross_pnl_paise: null }
    const page = { ...((await tradesPage('base', 0)(null).json()) as object), left_out: [left] }
    const { region } = await openTrades({
      [`GET ${RUN}/trades?adjustment=base&limit=500`]: json(page),
    })
    expect(await within(region).findByText(/1 leg left out of every figure/)).toBeInTheDocument()
    expect(within(region).getByRole('table', { name: 'Trades left out' })).toBeInTheDocument()
  })

  it('takes any DTE typed, and refuses what is no list of days', async () => {
    const { sent, region } = await openTrades({
      [`GET ${RUN}/trades?adjustment=base&dte=11&limit=500`]: tradesPage('base', 0),
    })
    await userEvent.type(within(region).getByLabelText('Other DTE'), '11')
    await waitFor(() => expect(asked(sent, 'adjustment=base&dte=11&limit=500')).toBe(true))
    await userEvent.type(within(region).getByLabelText('Other DTE'), 'x')
    expect(await within(region).findByRole('alert')).toHaveTextContent('whole days')
  })

  it('filters by month, leg, exit reason, win or loss and date range', async () => {
    const query =
      'adjustment=base&month=2026-10&date_from=2026-10-20&date_to=2026-10-21&leg=1&exit_reason=target&result=win&limit=500'
    const { sent, region } = await openTrades({ [`GET ${RUN}/trades?${query}`]: tradesPage('base', 0) })
    const inside = within(region)
    await userEvent.selectOptions(inside.getByLabelText('Month'), '2026-10')
    await userEvent.type(inside.getByLabelText('Leg'), '2')
    await userEvent.selectOptions(inside.getByLabelText('Exit reason'), 'target')
    await userEvent.selectOptions(inside.getByLabelText('Win or loss'), 'win')
    await userEvent.type(inside.getByLabelText('From'), '2026-10-20')
    await userEvent.type(inside.getByLabelText('To'), '2026-10-21')
    await waitFor(() => expect(asked(sent, query)).toBe(true))
  })

  it('recomputes the tiles above the table for the filtered set', async () => {
    const page = json({
      view: 'base',
      items: [TRADE],
      next_cursor: null,
      total: 1,
      metrics: {
        trades: { value: 1, n: 1, unit: 'count' },
        win_rate: { value: 1, n: 1, unit: 'ratio' },
        avg_win: { value: 131686, n: 1, unit: 'paise' },
        avg_loss: { value: null, n: 0, unit: 'paise' },
        legs: 2,
        trades_counted: 'positions',
      },
    })
    const { region } = await openTrades({ [`GET ${RUN}/trades?adjustment=base&result=win&limit=500`]: page })
    await userEvent.selectOptions(within(region).getByLabelText('Win or loss'), 'win')
    const tiles = await within(region).findByLabelText('Metrics of the filtered trades')
    expect(
      await within(within(tiles).getByRole('group', { name: 'Win rate' })).findByText('100.0%'),
    ).toBeInTheDocument()
    expect(within(within(tiles).getByRole('group', { name: 'Average win' })).getByText('₹1,316.86')).toBeInTheDocument()
    expect(within(within(tiles).getByRole('group', { name: 'Average loss' })).getByText('unknown')).toBeInTheDocument()
    expect(within(within(tiles).getByRole('group', { name: 'Trades' })).getByText('1 position')).toBeInTheDocument()
    expect(within(within(tiles).getByRole('group', { name: 'Trades' })).getByText('2 legs')).toBeInTheDocument()
    expect(within(within(tiles).getByRole('group', { name: 'Win rate' })).getByText('1 position')).toBeInTheDocument()
    expect(within(within(tiles).getByRole('group', { name: 'Average win' })).getByText('1 win')).toBeInTheDocument()
    expect(within(region).getByText('The filter keeps 1 trade')).toBeInTheDocument()
    expect(within(region).getByText('Showing 1 of 1 trade')).toBeInTheDocument()
  })

  it('never reads the legs of a page counted by position from its count of positions', async () => {
    const page = json({
      view: 'base',
      items: [TRADE],
      next_cursor: null,
      total: 1,
      metrics: {
        trades: { value: 1, n: 1, unit: 'count' },
        win_rate: { value: 1, n: 1, unit: 'ratio' },
        avg_win: { value: 131686, n: 1, unit: 'paise' },
        avg_loss: { value: null, n: 0, unit: 'paise' },
        trades_counted: 'positions',
      },
    })
    const { region } = await openTrades({ [`GET ${RUN}/trades?adjustment=base&result=win&limit=500`]: page })
    await userEvent.selectOptions(within(region).getByLabelText('Win or loss'), 'win')
    const tiles = await within(region).findByLabelText('Metrics of the filtered trades')
    const trades = within(tiles).getByRole('group', { name: 'Trades' })
    expect(await within(trades).findByText('unknown legs')).toBeInTheDocument()
    expect(within(trades).getByText('1 position')).toBeInTheDocument()
  })

  it('shows every column of the trade, unknown where the value is absent', async () => {
    const open = {
      ...TRADE,
      trade_id: 2,
      exit_ts: null,
      exit_price_paise: null,
      net_pnl_nano_paise: null,
      gross_pnl_paise: null,
      exit_reason: null,
      holding_seconds: null,
      option_type: null,
      strike_paise: null,
      expiry: null,
      dte: null,
    }
    const { region } = await openTrades({
      [`GET ${RUN}/trades?adjustment=base&limit=500`]: tradesPage('base', 0, [TRADE, open]),
    })
    const table = await within(region).findByRole('table', { name: 'Trades' })
    const headers = within(table)
      .getAllByRole('columnheader')
      .map((header) => header.textContent)
    expect(headers).toEqual([
      'Entry',
      'Leg',
      'Side',
      'Net',
      'Exit reason',
      'Position',
      'Exit',
      'Instrument',
      'DTE',
      'Day',
      'Qty',
      'Entry price',
      'Exit price',
      'Gross',
      'Measured slippage',
      '% slippage',
      'Charges',
      'MAE',
      'MFE',
      'Why',
    ])
    expect(
      within(table)
        .getAllByRole('columnheader')
        .filter((header) => header.hasAttribute('data-pinned'))
        .map((header) => header.textContent),
    ).toEqual(['Entry', 'Leg', 'Side', 'Net', 'Exit reason'])
    const rows = within(table).getAllByRole('row')
    const cells = (row: HTMLElement) =>
      within(row)
        .getAllByRole('cell')
        .map((cell) => cell.textContent)
    expect(cells(rows[1])).toEqual([
      '2026-10-19 09:20',
      '1',
      'sell',
      '₹1,316.86',
      'exit time',
      '1',
      '2026-10-19 15:15',
      'NIFTY 25,000 CE 2026-10-20',
      '1',
      'mon',
      '65',
      '₹101.70',
      '₹80.30',
      '₹1,391.00',
      '₹13.00',
      'unknown',
      '₹14.99',
      '-₹420.00',
      '₹1,510.00',
      'unknown',
    ])
    const absent = cells(rows[2])
    expect(absent[6]).toBe('unknown')
    expect(absent[7]).toBe('NIFTY')
    expect(absent[8]).toBe('unknown')
    expect(absent[12]).toBe('unknown')
    expect(absent[13]).toBe('unknown')
    expect(absent[3]).toBe('unknown')
    expect(absent[4]).toBe('unknown')
  })

  it('hides a column from its picker, never a pinned one, and shows each filter set as a chip that removes it', async () => {
    const page = tradesPage('base', 0)
    const { region } = await openTrades({ [`GET ${RUN}/trades?adjustment=base&dte=0&limit=500`]: page })
    await userEvent.click(within(region).getByRole('button', { name: 'Columns' }))
    const picker = within(region).getByRole('group', { name: 'Columns shown' })
    expect(within(picker).queryByLabelText('Entry')).not.toBeInTheDocument()
    await userEvent.click(within(picker).getByLabelText('MAE'))
    const table = within(region).getByRole('table', { name: 'Trades' })
    expect(within(table).queryByRole('columnheader', { name: 'MAE' })).not.toBeInTheDocument()
    expect(within(table).getByRole('columnheader', { name: 'MFE' })).toBeInTheDocument()
    await userEvent.click(within(region).getByRole('button', { name: 'Filter' }))
    await userEvent.click(within(within(region).getByRole('group', { name: 'DTE' })).getByLabelText('0'))
    const chips = within(region).getByRole('group', { name: 'Filters set' })
    await userEvent.click(within(chips).getByRole('button', { name: 'Remove DTE 0' }))
    expect(within(region).queryByRole('group', { name: 'Filters set' })).not.toBeInTheDocument()
  })

  it('reads the "why" of a trade from its day\'s events', async () => {
    const event = {
      ts: TRADE.entry_ts - 1000,
      date: '2026-10-19',
      kind: 'order',
      leg: 0,
      key: CALL_KEY,
      detail: { reason: 'entry' },
    }
    const { region } = await openTrades({
      [`GET ${RUN}/events?date=2026-10-19&limit=500`]: json({ items: [event], next_cursor: null, total: 1 }),
    })
    expect(await within(region).findByRole('cell', { name: 'Order: entry' })).toBeInTheDocument()
    expect(
      whyOf(TRADE, [
        event,
        { ...event, kind: 're_entry_armed', detail: { on: 'stop_loss' }, ts: TRADE.entry_ts + 1000 },
        { ...event, kind: 'skip_filter', leg: 1 },
        { ...event, kind: 'late', ts: (TRADE.exit_ts ?? 0) + 1000 },
        { ...event, kind: 'other', key: 'FUT:NFO:NIFTY:2026-10-27' },
        { ...event, kind: 'gap', detail: {} },
      ]),
    ).toBe('Order: entry; Re-entry armed: stop loss; Gap in the data')
  })

  it('pages through the trades with the cursor the server gave', async () => {
    const page = (cursor: string | null, trade: number) =>
      json({
        view: 'base',
        items: [{ ...TRADE, trade_id: trade, entry_date: `2026-10-2${trade}` }],
        next_cursor: cursor,
        total: 2,
        metrics: metrics(0, 2),
      })
    const { sent, region } = await openTrades({
      [`GET ${RUN}/trades?adjustment=base&limit=500`]: page('next', 1),
      [`GET ${RUN}/trades?adjustment=base&limit=500&cursor=next`]: page(null, 2),
    })
    expect(await within(region).findByText('Showing 1 of 2 trades')).toBeInTheDocument()
    await userEvent.click(within(region).getByRole('button', { name: 'More trades' }))
    await waitFor(() => expect(asked(sent, 'adjustment=base&limit=500&cursor=next')).toBe(true))
    expect(await within(region).findByText('Showing 2 of 2 trades')).toBeInTheDocument()
    expect(within(region).queryByRole('button', { name: 'More trades' })).not.toBeInTheDocument()
  })

  it('keeps its day filters as an adjustment for the panel to apply, and says what stays a view', async () => {
    const days = [DAY, { ...DAY, date: '2026-10-20' }, { ...DAY, date: '2026-10-21' }]
    const { region, sent } = await openTrades({
      [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days }),
      [`GET ${RUN}/trades?adjustment=base&dte=0&limit=500`]: tradesPage('base', 0),
      [`GET ${RUN}/trades?adjustment=base&dte=0&weekday=mon&limit=500`]: tradesPage('base', 0),
      [`GET ${RUN}/trades?adjustment=base&dte=0&weekday=mon&date_from=2026-10-20&limit=500`]: tradesPage('base', 0),
      [`POST ${RUN}/adjustments`]: json(
        { adjustment_id: 'a1', settings: {}, metrics: metrics(0, 1), trial_recorded: true },
        201,
      ),
    })
    const keep = within(region).getByRole('button', { name: 'Keep as adjustment' })
    expect(keep).toBeDisabled()
    await userEvent.click(within(within(region).getByRole('group', { name: 'DTE' })).getByLabelText('0'))
    await userEvent.click(within(within(region).getByRole('group', { name: 'Weekday' })).getByLabelText('mon'))
    await userEvent.type(within(region).getByLabelText('From'), '2026-10-20')
    await userEvent.click(keep)
    expect(
      await within(region).findByText(
        'The day filters are in the adjustments panel: Apply records them as one more trial.',
      ),
    ).toBeInTheDocument()
    const panel = screen.getByRole('region', { name: 'Adjustments' })
    await userEvent.click(within(panel).getByRole('button', { name: 'Apply' }))
    await waitFor(() => expect(sent.filter((each) => each.method === 'POST')).toHaveLength(1))
    expect(sent.find((each) => each.method === 'POST')?.body).toMatchObject({
      settings: { dte: [0], weekdays: ['mon'], excluded_dates: ['2026-10-19'] },
    })
  })

  it('turns only day filters into settings: a month or range into the dates left out', () => {
    const days = [DAY, { ...DAY, date: '2026-10-20' }, { ...DAY, date: '2026-11-02' }]
    expect(dayFilters(NO_TRADE_FILTERS, days)).toBeNull()
    expect(dayFilters({ ...NO_TRADE_FILTERS, result: 'win', leg: '2', exitReason: 'target' }, days)).toBeNull()
    expect(dayFilters({ ...NO_TRADE_FILTERS, dte: [1], moreDte: '8' }, days)).toEqual({
      dte: [1, 8],
      weekdays: null,
      excluded_dates: null,
    })
    expect(dayFilters({ ...NO_TRADE_FILTERS, month: '2026-11' }, days)).toEqual({
      dte: null,
      weekdays: null,
      excluded_dates: ['2026-10-19', '2026-10-20'],
    })
    expect(dayFilters({ ...NO_TRADE_FILTERS, to: '2026-10-19' }, days)?.excluded_dates).toEqual([
      '2026-10-20',
      '2026-11-02',
    ])
  })

  it('offers no keeping to a grantee, who may not adjust', async () => {
    const { region } = await openTrades({ [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben' }) })
    expect(within(region).queryByRole('button', { name: 'Keep as adjustment' })).not.toBeInTheDocument()
  })
})
