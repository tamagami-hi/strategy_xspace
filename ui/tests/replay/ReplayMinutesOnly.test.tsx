import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { UnderlyingEntry } from '../../src/api/types'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { GRID } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { CATALOGUE, pressWatch, replayRoutes } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const DAY = '2019-03-28'
const NO_SKIPS = { partial: 0, misnamed: 0, wrong_year: 0 }

function minutesOnly(name: string, kind: 'index' | 'stock'): UnderlyingEntry {
  return {
    name,
    kind,
    exchange: 'NSE',
    instruments: [],
    untrusted_days: [],
    unregistered_days: [],
    backtestable: false,
    reasons: [{ code: 'minutes_only', instrument: null, message: `the archive holds no day of ${name}` }],
  }
}

const WITH_MINUTES_ONLY = {
  ...CATALOGUE,
  underlyings: [...CATALOGUE.underlyings, minutesOnly('FINNIFTY', 'index'), minutesOnly('TATAELXSI', 'stock')],
}

function candleDays(source: string, days: object[]) {
  return { source, timeframe: '1MIN', step_seconds: 60, days, skipped: NO_SKIPS, unreadable: [], reason: null }
}

function routes() {
  return replayRoutes({
    'GET /api/v1/market/underlyings': json(WITH_MINUTES_ONLY),
    'GET /api/v1/market/candle-days?source=index:FINNIFTY': json(
      candleDays('index:FINNIFTY', [{ date: DAY, spot: true, chain: true, vix: true }]),
    ),
    'POST /api/v1/replays': json(
      {
        replay_id: 'r1',
        source: 'candles',
        grid: { ...GRID, step_seconds: 60 },
        chain: { expiry: DAY, strikes: [1_150_000, 1_160_000] },
        candles: { files: [`1MIN/CHAIN/NSE/FINNIFTY/2019/${DAY}.bin.zst`], refused_frames: {}, no_chain: null },
      },
      201,
    ),
  })
}

describe('an underlying only the minute candles hold (SRC-13, row 173)', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('is offered in its group and marked minutes only', async () => {
    renderAt('/replay', routes())
    const picker = await screen.findByLabelText('Underlying')
    await within(picker).findByRole('option', { name: 'FINNIFTY, minutes only' })
    const named = (label: string) =>
      within(within(picker).getByRole('group', { name: label }))
        .getAllByRole('option')
        .map((each) => each.textContent)
    expect(named('Indices, with their option chains')).toEqual(['NIFTY', 'FINNIFTY, minutes only'])
    expect(named('F&O stocks')).toEqual(['TATAELXSI, minutes only'])
  })

  it('lists its candle days alone, reading no archive days, and opens one from its candles', async () => {
    const { sent } = renderAt('/replay', routes())
    await screen.findByRole('option', { name: 'FINNIFTY, minutes only' })
    await userEvent.selectOptions(screen.getByLabelText('Underlying'), 'FINNIFTY')
    await screen.findByRole('option', { name: `${DAY} (minute candles)` })
    await userEvent.selectOptions(screen.getByLabelText('Day'), DAY)
    expect(screen.queryByLabelText('Data')).not.toBeInTheDocument()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(sent.filter((each) => each.path.startsWith('/api/v1/market/days'))).toEqual([])
    const opened = sent.filter((each) => each.method === 'POST' && each.path === '/api/v1/replays')
    expect(opened.map((each) => each.body)).toEqual([{ date: DAY, underlying: 'FINNIFTY', source: 'candles' }])
  })
})
