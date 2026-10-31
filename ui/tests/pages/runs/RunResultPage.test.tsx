import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { tradesQuery } from '../../../src/api/queries/results'
import { LOT, metrics } from '../../results/fixtures'
import { json } from '../admin/serve'
import { renderAt } from '../../support/routed'

const RUN = '/api/v1/runs/r1'
const DETAIL = {
  id: 'r1',
  name: 'straddle Oct',
  strategy: { id: 's1', name: 'straddle', version: 1 },
  date_from: '2026-10-19',
  date_to: '2026-10-28',
  status: 'done',
  current_adjustment_id: null,
  days_done: 7,
  days_total: 7,
  shared_by: null,
  error: null,
  job: null,
}
const TRADE = {
  trade_id: 1,
  leg: 0,
  option_type: 'CE',
  strike_paise: 2500000,
  dte: 1,
  weekday: 'mon',
  side: 'sell',
  quantity: 65,
  entry_ts: 1792381801000,
  exit_ts: 1792403101000,
  entry_price_paise: 10170,
  exit_price_paise: 8030,
  gross_pnl_paise: 139100,
  charges_nano_paise: '1499434927656',
  net_pnl_nano_paise: '131685565072344',
  exit_reason: 'time_exit',
}

function trades(view: string, net: number) {
  return json({
    view,
    items: [TRADE],
    next_cursor: null,
    total: 1,
    metrics: { ...metrics(net, 1) },
  })
}

function results(view: string, net: number, trades: number) {
  return {
    [`GET ${RUN}/metrics?adjustment=${view}`]: json({ view, metrics: metrics(net, trades) }),
    [`GET ${RUN}/daily?adjustment=${view}`]: json({
      view,
      days: [{ date: '2026-10-19', status: 'traded', trades: 2, net_pnl_paise: net, kept: true }],
    }),
    [`GET ${RUN}/equity?adjustment=${view}`]: json({ view, points: [{ date: '2026-10-19', equity_paise: net }] }),
  }
}

describe('the run result', () => {
  it('shows the base view, and an applied adjustment changes the tiles with no new run', async () => {
    let applied = false
    renderAt('/runs/r1', {
      [`GET ${RUN}`]: json(DETAIL),
      ...results('base', -346903, 13),
      ...results('a1', -1041001, 7),
      [`GET ${RUN}/trades?adjustment=base&limit=100`]: trades('base', -346903),
      [`GET ${RUN}/trades?adjustment=a1&limit=100`]: trades('a1', -1041001),
      [`GET ${RUN}/adjustments`]: () =>
        Response.json({
          current_adjustment_id: applied ? 'a1' : null,
          items: applied
            ? [
                {
                  adjustment_id: 'a1',
                  settings: { slippage_pct_ppb: 15000000, slippage_scope: 'every_fill', vix: null, dte: null, weekdays: null },
                  created_ts: 0,
                  created_by: 'ann',
                  metrics: metrics(-1041001, 7),
                },
              ]
            : [],
        }),
      [`POST ${RUN}/adjustments`]: () => {
        applied = true
        return Response.json({ adjustment_id: 'a1', settings: {}, metrics: { ...metrics(-1041001, 7), family_trials: 2 }, trial_recorded: true }, { status: 201 })
      },
    })
    expect(await screen.findByText("The base view: the strategy's own filters and slippage percentage")).toBeInTheDocument()
    const net = () => within(screen.getByRole('group', { name: 'Net P&L' }))
    await screen.findByRole('group', { name: 'Net P&L' })
    expect(await net().findByText('-₹3,469.03')).toBeInTheDocument()
    expect(await screen.findByRole('cell', { name: '₹1,316.86' })).toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Equity' })).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Slippage %'), '1.5')
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    expect(await screen.findByText('An adjustment: slippage 1.5%; no VIX rule; every DTE; every weekday')).toBeInTheDocument()
    expect(await net().findByText('-₹10,410.01')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Base view' }))
    expect(await net().findByText('-₹3,469.03')).toBeInTheDocument()
  })

  it('filters the trades by DTE and weekday through the query', async () => {
    const { sent } = renderAt('/runs/r1', {
      [`GET ${RUN}`]: json(DETAIL),
      ...results('base', -346903, 13),
      [`GET ${RUN}/trades?adjustment=base&limit=100`]: trades('base', -346903),
      [`GET ${RUN}/trades?adjustment=base&dte=0&limit=100`]: trades('base', 0),
      [`GET ${RUN}/trades?adjustment=base&dte=0&weekday=mon&limit=100`]: trades('base', 0),
      [`GET ${RUN}/adjustments`]: json({ current_adjustment_id: null, items: [] }),
    })
    const filters = await screen.findByRole('region', { name: 'Trades' })
    await userEvent.click(within(within(filters).getByRole('group', { name: 'DTE' })).getByLabelText('0'))
    await userEvent.click(within(within(filters).getByRole('group', { name: 'Weekday' })).getByLabelText('mon'))
    await waitFor(() =>
      expect(sent.map((each) => each.path)).toContain(`${RUN}/trades?adjustment=base&dte=0&weekday=mon&limit=100`),
    )
    expect(await within(filters).findByText(/The filter keeps 1 trades/)).toBeInTheDocument()
    expect(tradesQuery('a1', { dte: [4, 0], weekdays: ['tue'] }, 'b2Zmc2V0LjE')).toBe(
      'adjustment=a1&dte=0,4&weekday=tue&limit=100&cursor=b2Zmc2V0LjE',
    )
  })

  it('pages through the trades with the cursor the server gave', async () => {
    const page = (cursor: string | null, trade: number) =>
      json({ view: 'base', items: [{ ...TRADE, trade_id: trade }], next_cursor: cursor, total: 2, metrics: metrics(0, 2) })
    const { sent } = renderAt('/runs/r1', {
      [`GET ${RUN}`]: json(DETAIL),
      ...results('base', -346903, 13),
      [`GET ${RUN}/trades?adjustment=base&limit=100`]: page('next', 1),
      [`GET ${RUN}/trades?adjustment=base&limit=100&cursor=next`]: page(null, 2),
      [`GET ${RUN}/adjustments`]: json({ current_adjustment_id: null, items: [] }),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Next page' }))
    await waitFor(() => expect(sent.map((each) => each.path)).toContain(`${RUN}/trades?adjustment=base&limit=100&cursor=next`))
    await userEvent.click(await screen.findByRole('button', { name: 'Previous page' }))
    expect(await screen.findByRole('button', { name: 'Next page' })).toBeInTheDocument()
  })

  it("names the unverified lot-size row from the run's job", async () => {
    const job = {
      job_id: 'j1',
      kind: 'builder_run',
      target: { run_id: 'r1' },
      status: 'done',
      progress: { charge_rows: [], lot_size_rows: [LOT] },
      reason: null,
      starts_after_ts: null,
      error: null,
    }
    renderAt('/runs/r1', {
      [`GET ${RUN}`]: json({ ...DETAIL, job }),
      ...results('base', -346903, 13),
      [`GET ${RUN}/trades?adjustment=base&limit=100`]: trades('base', -346903),
      [`GET ${RUN}/adjustments`]: json({ current_adjustment_id: null, items: [] }),
    })
    await screen.findByRole('group', { name: 'Net P&L' })
    expect(screen.queryByRole('note')?.textContent).toBe(
      'Lot size from an unverified row: 65, NIFTY index_option, from the expiry 2026-01-06',
    )
  })

  it('says how far a run that is not done has come', async () => {
    renderAt('/runs/r1', { [`GET ${RUN}`]: json({ ...DETAIL, status: 'running', days_done: 3 }) })
    expect(await screen.findByText('The run is running: 3 of 7 days')).toBeInTheDocument()
  })
})
