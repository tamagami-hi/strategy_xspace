import { cleanup, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const STORED = { path: 'adverse', slippage_paise: 50, iv: null }

function onCandles(candles: object | null) {
  const detail = { ...DETAIL, data_mode: 'ohlc', bar_timeframe: '1m', candles }
  renderAt('/runs/r1', runRoutes({ [`GET ${RUN}`]: json(detail) }))
}

describe("a run's delta on candles", () => {
  it('names our own delta where the run stored it', async () => {
    onCandles({ ...STORED, delta: 'black76' })
    expect(await screen.findByText('Delta: Ours (Black-76 on each close)')).toBeInTheDocument()
  })

  it("names FYERS' own for a run stored before the setting", async () => {
    onCandles(STORED)
    expect(await screen.findByText("Delta: FYERS' own (2 decimals; ours in the gaps)")).toBeInTheDocument()
  })

  it('names whose IV was kept at each entry, and what a run stored before the choice kept', async () => {
    onCandles({ ...STORED, entry_iv: 'own' })
    expect(await screen.findByText('IV kept at each entry: Ours, at the moment of the entry')).toBeInTheDocument()
    cleanup()
    onCandles(STORED)
    expect(await screen.findByText('IV kept at each entry: none, since the run chose no IV form')).toBeInTheDocument()
  })

  it('names no delta for a run on seconds', async () => {
    onCandles(null)
    await screen.findByRole('tab', { name: 'Trades' })
    expect(screen.queryByText(/^Delta: /)).not.toBeInTheDocument()
    expect(screen.queryByText(/^IV kept at each entry/)).not.toBeInTheDocument()
  })
})
