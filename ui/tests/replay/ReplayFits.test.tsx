import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { type Route, changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DAY, PATH, pressWatch, replayRoutes } from './page'

vi.mock('lightweight-charts', () => ({
  createChart: () => ({
    addSeries: () => ({ setData: vi.fn(), update: vi.fn(), applyOptions: vi.fn() }),
    remove: vi.fn(),
    applyOptions: vi.fn(),
    timeScale: () => ({ fitContent: vi.fn(), applyOptions: vi.fn(), options: () => ({ barSpacing: 6 }), width: () => 0 }),
    subscribeCrosshairMove: vi.fn(),
  }),
  createSeriesMarkers: () => ({ setMarkers: vi.fn() }),
  LineSeries: 'line',
  CandlestickSeries: 'candles',
}))

const DAYS = {
  days: [{ date: DAY, in_store: true, seconds: 22_460, expiry: '2026-11-03', schema_version: 2, axis_trusted: true }],
}

function index(name: string, exchange: string) {
  return {
    name,
    kind: 'index',
    exchange,
    instruments: [],
    untrusted_days: [],
    unregistered_days: [],
    backtestable: true,
    reasons: [],
  }
}

function row(id: string, name: string, underlyings: string[]) {
  return { id, name, latest_version: underlyings.length, updated_ts: 0, runs: 0, underlyings }
}

function detail(id: string, name: string, traded: string[]) {
  return {
    id,
    name,
    latest_version: traded.length,
    versions: traded.map((underlying, index) => ({ version: index + 1, created_ts: 0, underlying })),
  }
}

function strategies(items: ReturnType<typeof row>[]) {
  return json({ items, next_cursor: null, total: items.length })
}

const ROUTES: Record<string, Route> = {
  'GET /api/v1/market/underlyings': json({
    as_of_ts: 0,
    range: null,
    include_untrusted_days: false,
    underlyings: [index('NIFTY', 'NSE'), index('SENSEX', 'BSE')],
  }),
  'GET /api/v1/market/days?source=index:SENSEX': json(DAYS),
  'GET /api/v1/strategies?limit=500': strategies([
    row('s1', 'straddle', ['NIFTY']),
    row('s2', 'SENSEX Short', ['NIFTY', 'SENSEX']),
  ]),
  'GET /api/v1/strategies/s1': json(detail('s1', 'straddle', ['NIFTY'])),
  'GET /api/v1/strategies/s2': json(detail('s2', 'SENSEX Short', ['NIFTY', 'SENSEX', 'NIFTY'])),
}
const SENSEX_PATH = PATH.replace('NIFTY', 'SENSEX')

async function option(name: string) {
  return screen.findByRole('option', { name })
}

describe('the strategies a replay offers', () => {
  it("names each strategy's underlyings and offers those that trade the day's", async () => {
    renderAt(SENSEX_PATH, replayRoutes(ROUTES))
    expect(await option('straddle (NIFTY)')).toBeDisabled()
    expect(await option('SENSEX Short (NIFTY, SENSEX)')).toBeEnabled()
    expect(screen.getByText('A strategy that does not trade SENSEX cannot be attached to this day.')).toBeInTheDocument()
  })

  it('says nothing of other underlyings while every strategy fits', async () => {
    renderAt(PATH, replayRoutes(ROUTES))
    expect(await option('straddle (NIFTY)')).toBeEnabled()
    expect(screen.queryByText(/cannot be attached to this day/)).not.toBeInTheDocument()
  })

  it('offers every strategy until an underlying is chosen', async () => {
    renderAt('/replay', replayRoutes(ROUTES))
    expect(await option('straddle (NIFTY)')).toBeEnabled()
    expect(await option('SENSEX Short (NIFTY, SENSEX)')).toBeEnabled()
  })

  it("offers the versions that trade the day's underlying, the newest of them first chosen", async () => {
    const { sent } = renderAt(PATH, replayRoutes(ROUTES))
    await option('SENSEX Short (NIFTY, SENSEX)')
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's2')
    await option('version 3')
    const versions = [...(screen.getByLabelText('Version') as HTMLSelectElement).options]
    expect(versions.map((each) => each.textContent)).toEqual(['version 1', 'version 3'])
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toMatchObject({ strategy: { strategy_id: 's2', strategy_version: 3 } })
  })

  it("takes the version of the day's underlying when the underlying changes", async () => {
    renderAt(PATH, replayRoutes(ROUTES))
    await option('SENSEX Short (NIFTY, SENSEX)')
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's2')
    await option('version 1')
    await userEvent.selectOptions(screen.getByLabelText('Version'), '1')
    await userEvent.selectOptions(screen.getByLabelText('Underlying'), 'SENSEX')
    await waitFor(() => expect(screen.getByLabelText('Version')).toHaveValue('2'))
    expect(screen.queryByRole('option', { name: 'version 1' })).not.toBeInTheDocument()
  })

  it('drops a picked strategy when the underlying changes to one it does not trade', async () => {
    renderAt(PATH, replayRoutes(ROUTES))
    await option('straddle (NIFTY)')
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await option('version 1')
    await userEvent.selectOptions(screen.getByLabelText('Underlying'), 'SENSEX')
    expect(screen.getByLabelText('Strategy')).toHaveValue('')
    expect(screen.queryByLabelText('Version')).not.toBeInTheDocument()
  })
})
