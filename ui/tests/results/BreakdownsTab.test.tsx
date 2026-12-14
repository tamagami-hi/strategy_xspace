import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { breakdownFigure } from '../../src/charts/BreakdownBars'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { THEME } from '../charts/themes'
import { drawn, resetCharts } from './plotting'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const ROW = {
  key: '0',
  trades: 12,
  win_rate: 0.75,
  net_pnl_paise: 346903,
  avg_win_paise: 84225,
  avg_loss_paise: -276231,
  max_profit_paise: 173486,
  max_loss_paise: -761896,
}

function breakdown(by: string, rows: unknown[]) {
  return json({ by, rows })
}

async function openBreakdowns(extra = {}) {
  const shown = renderAt('/runs/r1', runRoutes(extra))
  await userEvent.click(await screen.findByRole('tab', { name: 'Breakdowns' }))
  return shown
}

describe('the breakdowns tab', () => {
  beforeEach(resetCharts)

  it('draws bars and a table of the view, by DTE first', async () => {
    await openBreakdowns({ [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: breakdown('dte', [ROW]) })
    const table = await screen.findByRole('table', { name: 'By DTE' })
    expect(within(table).getAllByRole('columnheader').map((header) => header.textContent)).toEqual([
      'DTE',
      'Legs',
      'Win rate',
      'Net',
      'Average win',
      'Average loss',
      'Max profit',
      'Max loss',
    ])
    expect(within(table).getAllByRole('cell').map((cell) => cell.textContent)).toEqual([
      '0',
      '12',
      '75.0%',
      '₹3,469.03',
      '₹842.25',
      '-₹2,762.31',
      '₹1,734.86',
      '-₹7,618.96',
    ])
    expect(screen.getByRole('img', { name: 'Net P&L by DTE' })).toBeInTheDocument()
    expect(drawn.at(-1)?.figure.data).toMatchObject([{ type: 'bar', x: ['0'], y: [3469.03] }])
  })

  it.each([
    ['weekday', 'Weekday'],
    ['month', 'Month'],
    ['hour', 'Hour of entry'],
    ['exit_reason', 'Exit reason'],
    ['leg', 'Leg'],
    ['vix_band', 'VIX band'],
  ])('asks by %s', async (by, label) => {
    const { sent } = await openBreakdowns({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: breakdown('dte', []),
      [`GET ${RUN}/breakdown?adjustment=base&by=${by}`]: breakdown(by, [{ ...ROW, key: 'first' }]),
    })
    await userEvent.selectOptions(await screen.findByLabelText('Break down by'), by)
    expect(await screen.findByRole('table', { name: `By ${label}` })).toBeInTheDocument()
    expect(sent.map((each) => each.path)).toContain(`${RUN}/breakdown?adjustment=base&by=${by}`)
  })

  it('counts the legs from one, as the trades do, and keeps the capitals of a name', async () => {
    await openBreakdowns({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: breakdown('dte', [ROW]),
      [`GET ${RUN}/breakdown?adjustment=base&by=leg`]: breakdown('leg', [ROW, { ...ROW, key: '3' }]),
    })
    expect(await screen.findByRole('heading', { name: 'Net P&L by DTE' })).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Break down by'), 'leg')
    const table = await screen.findByRole('table', { name: 'By Leg' })
    expect(within(table).getAllByRole('row').map((row) => within(row).queryAllByRole('cell')[0]?.textContent)).toEqual([undefined, '1', '4'])
    expect(drawn.at(-1)?.figure.data).toMatchObject([{ x: ['1', '4'] }])
    expect(screen.getByRole('heading', { name: 'Net P&L by leg' })).toBeInTheDocument()
  })

  it('warns that weekday and DTE are confounded', async () => {
    await openBreakdowns({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: breakdown('dte', []),
      [`GET ${RUN}/breakdown?adjustment=base&by=weekday`]: breakdown('weekday', [{ ...ROW, key: 'tue' }]),
    })
    await userEvent.selectOptions(await screen.findByLabelText('Break down by'), 'weekday')
    expect(await screen.findByText(/expiry moved from Thursday to Tuesday in 2025, so weekday and DTE are confounded/)).toBeInTheDocument()
  })

  it('says an unknown value is unknown in the table, and leaves it out of the bars', async () => {
    await openBreakdowns({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: breakdown('dte', [{ ...ROW, net_pnl_paise: null, win_rate: null }]),
    })
    const table = await screen.findByRole('table', { name: 'By DTE' })
    const cells = within(table).getAllByRole('cell').map((cell) => cell.textContent)
    expect(cells[2]).toBe('unknown')
    expect(cells[3]).toBe('unknown')
    expect(breakdownFigure('DTE', [{ ...ROW, net_pnl_paise: null }], THEME).data).toMatchObject([{ y: [null] }])
  })

  it('says when the view has no trades to break down, and when the route is not served', async () => {
    await openBreakdowns({ [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: breakdown('dte', []) })
    expect(await screen.findByText('No trades to break down in this view')).toBeInTheDocument()
  })

  it('shows the refusal when the server finds no breakdown', async () => {
    await openBreakdowns()
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
  })
})
