import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../../pages/admin/serve'
import { renderAt } from '../../support/routed'
import { TRADE, metrics, positionOf } from '../fixtures'
import { RUN, positionsPage, runRoutes } from '../serveRun'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

async function openTrades(extra = {}) {
  renderAt('/runs/r1', runRoutes(extra))
  await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
  return { region: await screen.findByRole('region', { name: 'Trades' }) }
}

function cells(row: HTMLElement) {
  return within(row)
    .getAllByRole('cell')
    .map((cell) => cell.textContent)
}

describe('a trade counted whole', () => {
  it('lists one row for each whole trade, in words, with what is not known named', async () => {
    const [call, put] = [TRADE, { ...TRADE, trade_id: 2, leg: 1, option_type: 'PE' }]
    const whole = positionOf([call, put], { exit_reasons: ['stop_loss', 'time_exit'], vix_entry_x100: 1420, dte: 0 })
    const open = positionOf([{ ...TRADE, trade_id: 3, position: 2 }], {
      exit_ts: null,
      exit_reasons: [],
      net_pnl_nano_paise: null,
      gross_pnl_paise: null,
      holding_seconds: null,
      dte: null,
      unknown: ['no_exit_price'],
    })
    const { region } = await openTrades({
      [`GET ${RUN}/positions?adjustment=base&limit=500`]: positionsPage('base', 0, [whole, open]),
    })
    const table = await within(region).findByRole('table', { name: 'Trades' })
    const headers = within(table).getAllByRole('columnheader')
    expect(headers.map((header) => header.textContent)).toEqual([
      'Entered',
      'Net profit',
      'How it closed',
      'Left',
      'Time held',
      'Traded on',
      'Weekday',
      'Underlying',
      'Legs',
      'India VIX',
      'Before charges',
      'Slippage met',
      'Slippage charged',
      'Charges',
    ])
    const pinned = headers.filter((header) => header.hasAttribute('data-pinned'))
    expect(pinned.map((header) => header.textContent)).toEqual(['Entered', 'Net profit'])
    const [, first, second] = within(table).getAllByRole('row')
    expect(cells(first)).toEqual([
      '2026-10-19 09:20',
      '₹1,316.86',
      'Stop loss, then exit time',
      '2026-10-19 15:15',
      '5 h 55 min',
      'Expiry day',
      'Monday',
      'NIFTY',
      '2',
      '14.20',
      '₹1,391.00',
      '₹13.00',
      'unknown',
      '₹14.99',
    ])
    const absent = cells(second)
    for (const at of [1, 2, 3, 4, 10]) {
      expect(absent[at], headers[at].textContent ?? '').toMatch(/^unknown/)
    }
    expect(absent[5]).toBe('unknown')
  })

  it('says on how many whole trades a part is unknown, never of the legs', async () => {
    const none = { value: null, n: 0, unit: 'paise' }
    const counts = { trades: { value: 99, n: 99, unit: 'count' }, legs: 396, trades_counted: 'positions' }
    const { region } = await openTrades({
      [`GET ${RUN}/positions?adjustment=base&limit=500`]: json({
        view: 'base',
        items: [positionOf([TRADE])],
        next_cursor: null,
        total: 99,
        metrics: { ...counts, win_rate: { value: null, n: 99, unit: 'ratio' }, avg_win: none, avg_loss: none },
        unknown: { parts: ['exit_price'], trades: 2 },
      }),
    })
    const rate = await within(region).findByRole('group', { name: 'Win rate' })
    expect(rate).toHaveTextContent('exit price unknown on 2 of 99 trades')
    expect(within(region).getByRole('group', { name: 'Trades' })).toHaveTextContent('396 legs')
  })

  it('says no expiry only of a trade whose instrument has none', async () => {
    const share = { ...TRADE, option_type: null, strike_paise: null, expiry: null, dte: null }
    const { region } = await openTrades({
      [`GET ${RUN}/positions?adjustment=base&limit=500`]: positionsPage('base', 0, [positionOf([share])]),
    })
    const table = await within(region).findByRole('table', { name: 'Trades' })
    expect(cells(within(table).getAllByRole('row')[1])[5]).toBe('no expiry')
  })

  it('opens a trade to its legs, each with every column it had, and closes it again', async () => {
    const other = { ...TRADE, trade_id: 2, leg: 1, net_pnl_nano_paise: null, exit_ts: null, exit_reason: null }
    const { region } = await openTrades({
      [`GET ${RUN}/positions?adjustment=base&limit=500`]: positionsPage('base', 0, [positionOf([TRADE, other])]),
    })
    expect(within(region).queryByRole('table', { name: /^Legs of the trade/ })).not.toBeInTheDocument()
    await userEvent.click(await within(region).findByRole('button', { name: '2026-10-19 09:20, show its legs' }))
    const legs = within(region).getByRole('table', { name: 'Legs of the trade entered 2026-10-19 09:20' })
    const headers = within(legs).getAllByRole('columnheader')
    expect(headers.map((header) => header.textContent)).toEqual([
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
    const [, first, second] = within(legs).getAllByRole('row')
    expect(cells(first)).toEqual([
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
    expect(cells(second).filter((_, at) => [3, 4, 6].includes(at))).toEqual(['unknown', 'unknown', 'unknown'])
    await userEvent.click(within(region).getByRole('button', { name: '2026-10-19 09:20, hide its legs' }))
    expect(within(region).queryByRole('table', { name: /^Legs of the trade/ })).not.toBeInTheDocument()
  })

  it('says a run kept before whole trades shows each leg on its own', async () => {
    const page = json({
      view: 'base',
      items: [positionOf([{ ...TRADE, position: null }])],
      next_cursor: null,
      total: 1,
      metrics: { ...metrics(0, 1), trades_counted: 'legs' },
    })
    const { region } = await openTrades({ [`GET ${RUN}/positions?adjustment=base&limit=500`]: page })
    expect(await within(region).findByText(/^This run was kept before whole trades were/)).toBeInTheDocument()
  })
})
