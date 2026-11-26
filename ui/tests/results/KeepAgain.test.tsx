import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DAY, metrics } from './fixtures'
import { resetCharts } from './plotting'
import { RUN, runRoutes, tradesPage, viewRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const SLIPPED = {
  slippage_pct_ppb: 15000000,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}
const ADJUSTED = { adjustment_id: 'a1', settings: SLIPPED, created_ts: 0, created_by: 'ann', metrics: metrics(-1041001, 7) }

function routes() {
  return runRoutes({
    ...viewRoutes('a1', -1041001, 7),
    [`GET ${RUN}/adjustments`]: json({ current_adjustment_id: null, items: [ADJUSTED] }),
    [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days: [DAY, { ...DAY, date: '2026-10-20' }] }),
    [`GET ${RUN}/trades?adjustment=base&dte=0&limit=500`]: tradesPage('base', 0),
    [`GET ${RUN}/trades?adjustment=base&dte=0&weekday=mon&limit=500`]: tradesPage('base', 0),
    [`POST ${RUN}/adjustments`]: json({ adjustment_id: 'a2', settings: SLIPPED, metrics: metrics(0, 1), trial_recorded: true }, 201),
  })
}

async function keep() {
  const trades = await screen.findByRole('region', { name: 'Trades' })
  await userEvent.click(within(trades).getByRole('button', { name: 'Keep as adjustment' }))
  return within(await screen.findByRole('dialog', { name: 'Adjust the result' }))
}

async function chooseView(name: string | RegExp) {
  await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
  await userEvent.click(await screen.findByRole('menuitemradio', { name }))
}

describe('keeping the day filters again on a view come back to', () => {
  beforeEach(resetCharts)

  it('opens the panel with the second filters kept, and applies those', async () => {
    const { sent } = renderAt('/runs/r1', routes())
    await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
    const trades = within(await screen.findByRole('region', { name: 'Trades' }))
    await userEvent.click(trades.getByRole('button', { name: 'Filter' }))
    await userEvent.click(within(trades.getByRole('group', { name: 'DTE' })).getByLabelText('0'))
    const first = await keep()
    expect(within(first.getByRole('group', { name: 'Keep weekdays' })).getByLabelText('tue')).toBeChecked()
    await userEvent.click(first.getByRole('button', { name: 'Close' }))
    await chooseView(/^slippage 1\.5%/)
    await chooseView('Base view')
    const again = within(await screen.findByRole('region', { name: 'Trades' }))
    await userEvent.click(within(again.getByRole('group', { name: 'Weekday' })).getByLabelText('mon'))
    const second = await keep()
    expect(within(second.getByRole('group', { name: 'Keep weekdays' })).getByLabelText('tue')).not.toBeChecked()
    await userEvent.click(second.getByRole('button', { name: 'Apply' }))
    await waitFor(() => expect(sent.filter((each) => each.method === 'POST')).toHaveLength(1))
    expect(sent.find((each) => each.method === 'POST')?.body).toMatchObject({ settings: { dte: [0], weekdays: ['mon'] } })
  })
})
