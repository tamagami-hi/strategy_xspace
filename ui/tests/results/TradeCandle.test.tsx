import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { TradeCandle, TradeRow } from '../../src/api/types'
import { CandleCell } from '../../src/results/TradeCandle'
import { tradeColumns } from '../../src/results/tradeColumns'
import { renderAt } from '../support/routed'
import { TRADE, positionOf } from './fixtures'
import { RUN, runRoutes, positionsPage } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const WEDNESDAY_0920 = Date.parse('2026-07-29T09:20:00+05:30')
const WEDNESDAY_1000 = Date.parse('2026-07-29T10:00:00+05:30')

const ENTRY: TradeCandle = {
  minute_start: WEDNESDAY_0920,
  open: 8000,
  high: 8050,
  low: 7970,
  close: 7980,
  frame: 'next_open',
  point: 'open',
}

const EXIT: TradeCandle = {
  minute_start: WEDNESDAY_1000,
  open: 7000,
  high: 32950,
  low: 6990,
  close: 32900,
  frame: 'extreme_2',
  point: 'high',
}

const CANDLE_TRADE: TradeRow = { ...TRADE, entry_candle: ENTRY, exit_candle: EXIT }

function keys(candles: boolean) {
  return tradeColumns('run', candles).map((column) => column.key)
}

describe("a candle trade's candles", () => {
  it('are columns of a candle run only', () => {
    expect(keys(false)).not.toContain('entry_candle')
    expect(keys(false)).not.toContain('exit_candle')
    expect(keys(true)).toEqual(expect.arrayContaining(['entry_candle', 'exit_candle']))
  })

  it("show the minute, its open, high, low and close, and mark the point the fill used", () => {
    const { container } = render(<CandleCell candle={EXIT} />)
    const cell = screen.getByLabelText(
      '10:00 candle: open ₹70.00, high ₹329.50, low ₹69.90, close ₹329.00; filled at its second extreme, the high',
    )
    expect(cell).toHaveTextContent('10:00')
    expect(cell).toHaveTextContent('O 70.00')
    expect(cell).toHaveTextContent('C 329.00')
    expect(cell).toHaveTextContent('2nd extreme')
    const used = container.querySelectorAll('mark')
    expect(used).toHaveLength(1)
    expect(used[0]).toHaveTextContent('H 329.50')
  })

  it("name a next-minute open as the open after the decision", () => {
    render(<CandleCell candle={ENTRY} />)
    expect(
      screen.getByLabelText(
        "09:20 candle: open ₹80.00, high ₹80.50, low ₹79.70, close ₹79.80; filled at the next minute's open, the open",
      ),
    ).toHaveTextContent('next open')
  })

  it('name a fill worked out between two frames, with how far along it was', () => {
    const crossed: TradeCandle = { ...EXIT, between: { from: 'extreme_1', fraction: 0.675 } }
    render(<CandleCell candle={crossed} />)
    expect(
      screen.getByLabelText(
        '10:00 candle: open ₹70.00, high ₹329.50, low ₹69.90, close ₹329.00; filled between its first extreme and its second extreme, 0.68 of the way, where it crossed',
      ),
    ).toHaveTextContent('between 1st extreme and 2nd extreme (0.68)')
  })

  it("say how far a stop's bar went past its fill, and a fill beyond its bar", () => {
    const past: TradeCandle = { ...EXIT, beyond_fill_paise: 20436 }
    const { unmount } = render(<CandleCell candle={past} />)
    expect(
      screen.getByLabelText(
        '10:00 candle: open ₹70.00, high ₹329.50, low ₹69.90, close ₹329.00; filled at its second extreme, the high; the bar went ₹204.36 past this stop\'s fill',
      ),
    ).toHaveTextContent('bar ₹204.36 past the fill')
    unmount()
    render(<CandleCell candle={{ ...EXIT, beyond_fill_paise: -50 }} />)
    expect(screen.getByText('filled ₹0.50 beyond the bar')).toBeInTheDocument()
  })

  it('read unknown where the trade has no such candle', () => {
    render(<CandleCell candle={null} />)
    expect(screen.getByText('unknown')).toBeInTheDocument()
  })

  it("appear among the legs of a candle run, and in no other run's", async () => {
    const page = `GET ${RUN}/positions?adjustment=base&limit=500`
    const candled = renderAt('/runs/r1', runRoutes({ [page]: positionsPage('base', 0, [positionOf([CANDLE_TRADE])]) }))
    await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
    const region = await screen.findByRole('region', { name: 'Trades' })
    await userEvent.click(await within(region).findByRole('button', { name: /show its legs$/ }))
    expect(await within(region).findByRole('columnheader', { name: 'Entry candle' })).toBeInTheDocument()
    expect(within(region).getByRole('columnheader', { name: 'Exit candle' })).toBeInTheDocument()
    candled.view.unmount()
    renderAt('/runs/r1', runRoutes())
    await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
    const plain = await screen.findByRole('region', { name: 'Trades' })
    await within(plain).findByRole('columnheader', { name: 'Entry' })
    expect(within(plain).queryByRole('columnheader', { name: 'Entry candle' })).toBeNull()
  })
})
