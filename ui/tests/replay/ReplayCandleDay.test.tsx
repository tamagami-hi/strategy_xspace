import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { type Route, type Sent, changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { GRID } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { CATALOGUE, DAY, OPTIONS, PICKING, futuresPath, pickTheStraddle, pressWatch, replayRoutes } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const CANDLE_DAYS = 'GET /api/v1/market/candle-days?source=index:NIFTY'
const OLD = '2019-03-28'
const SPOT_ONLY = '2018-04-02'
const NO_SKIPS = { partial: 0, misnamed: 0, wrong_year: 0 }
function candleDays(source: string, days: object[], more: object = {}) {
  return { source, timeframe: '1MIN', step_seconds: 60, days, skipped: NO_SKIPS, unreadable: [], reason: null, ...more }
}
const CANDLES = candleDays('index:NIFTY', [
  { date: SPOT_ONLY, spot: true, chain: false, vix: true },
  { date: OLD, spot: true, chain: true, vix: true },
  { date: '2026-08-20', spot: true, chain: true, vix: true },
  { date: DAY, spot: true, chain: true, vix: true },
])
const STEP = 60
const CANDLE_GRID = { ...GRID, step_seconds: STEP }
const FILES = { files: ['1MIN/CHAIN/NSE/NIFTY/2019/2019-03-28.bin.zst'], refused_frames: {}, no_chain: null }
const OPENED = {
  replay_id: 'r1',
  source: 'candles',
  grid: CANDLE_GRID,
  chain: { expiry: '2019-03-28', strikes: [1_150_000, 1_160_000] },
  candles: FILES,
}

function candleRoutes(overrides: Record<string, Route> = {}) {
  return replayRoutes({ [CANDLE_DAYS]: json(CANDLES), ...overrides })
}

function dayTexts() {
  return [...screen.getByLabelText<HTMLSelectElement>('Day').options].map((each) => each.textContent)
}

async function chooseDay(date: string) {
  await screen.findByRole('option', { name: new RegExp(`^${date} \\(`) })
  await userEvent.selectOptions(screen.getByLabelText('Day'), date)
}

function opened(sent: Sent[]) {
  return changes(sent).filter((each) => each.path === '/api/v1/replays')
}

describe('candle days in the picker', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it("merges the archive's days and the candle days newest first, grouped by year, each labelled by its data", async () => {
    renderAt('/replay?underlying=NIFTY', candleRoutes())
    await screen.findByRole('option', { name: new RegExp(`^${SPOT_ONLY}`) })
    expect(dayTexts()).toEqual([
      'choose one',
      `${DAY} (seconds and minute candles)`,
      '2026-10-28 (seconds, not stored yet, slower)',
      '2026-08-20 (seconds left out, axis untrusted; minute candles)',
      `${OLD} (minute candles)`,
      `${SPOT_ONLY} (minute candles, spot only)`,
    ])
    const day = screen.getByLabelText('Day')
    expect(within(day).getAllByRole('group').map((group) => group.getAttribute('label'))).toEqual(['2026', '2019', '2018'])
    expect(within(within(day).getByRole('group', { name: '2026' })).getAllByRole('option')).toHaveLength(3)
    expect(screen.getByRole('option', { name: /^2026-08-20/ })).toBeEnabled()
  })

  it('chooses the seconds first on a day that has both, and sends no source for them', async () => {
    const { sent } = renderAt(`/replay?date=${DAY}&underlying=NIFTY`, candleRoutes())
    await chooseDay(DAY)
    expect(screen.getByLabelText('Data')).toHaveValue('seconds')
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(opened(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY' })
  })

  it("opens the candles of a day that has both when they are chosen, sending source", async () => {
    const { sent } = renderAt(`/replay?date=${DAY}&underlying=NIFTY`, candleRoutes({ 'POST /api/v1/replays': json(OPENED, 201) }))
    await chooseDay(DAY)
    await userEvent.selectOptions(screen.getByLabelText('Data'), 'candles')
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(opened(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY', source: 'candles' })
    expect(screen.getByText(`Watching ${DAY}, NIFTY, minute candles, without a strategy`)).toBeInTheDocument()
  })

  it('opens a day held only in candles from its candles, with no choice of data to make', async () => {
    const { sent } = renderAt('/replay?underlying=NIFTY', candleRoutes({ 'POST /api/v1/replays': json(OPENED, 201) }))
    await chooseDay(OLD)
    expect(screen.queryByLabelText('Data')).not.toBeInTheDocument()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(opened(sent)[0].body).toEqual({ date: OLD, underlying: 'NIFTY', source: 'candles' })
  })

  it('opens a day with a spot file and no chain file, and says it has no chain', async () => {
    const reply = { ...OPENED, chain: null, candles: { ...FILES, no_chain: 'no chain file for this day' } }
    const { sent } = renderAt('/replay?underlying=NIFTY', candleRoutes({ 'POST /api/v1/replays': json(reply, 201) }))
    await chooseDay(SPOT_ONLY)
    expect(screen.getByText('No chain file for this day: it opens with the spot and India VIX.')).toBeInTheDocument()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(opened(sent)[0].body).toEqual({ date: SPOT_ONLY, underlying: 'NIFTY', source: 'candles' })
  })

  it("turns the strategy picker off on candles in the server's words, and attaches none", async () => {
    const { sent } = renderAt(
      `/replay?date=${DAY}&underlying=NIFTY`,
      candleRoutes({ ...PICKING, 'POST /api/v1/replays': json(OPENED, 201) }),
    )
    await chooseDay(DAY)
    await pickTheStraddle()
    expect(screen.getByLabelText('Strategy')).toBeEnabled()
    await userEvent.selectOptions(screen.getByLabelText('Data'), 'candles')
    expect(screen.getByLabelText('Strategy')).toBeDisabled()
    expect(screen.getByText(/cannot run on a candle day yet: it needs the OHLC data mode/)).toBeInTheDocument()
    expect(screen.queryByLabelText('Fills at')).not.toBeInTheDocument()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(opened(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY', source: 'candles' })
  })

  it('lists a stock\'s candle days beside its STOCKS days', async () => {
    const reliance = {
      ...CATALOGUE.underlyings[0],
      name: 'RELIANCE',
      kind: 'stock' as const,
      instruments: [{ ...OPTIONS, instrument: 'equity' as const, source: 'STOCKS', first_date: DAY }],
    }
    renderAt(
      '/replay?underlying=RELIANCE',
      replayRoutes({
        'GET /api/v1/market/underlyings': json({ ...CATALOGUE, underlyings: [reliance] }),
        'GET /api/v1/market/days?source=stocks': json({
          days: [{ date: DAY, in_store: true, seconds: 22_460, expiry: null, schema_version: null, axis_trusted: true }],
        }),
        'GET /api/v1/market/candle-days?source=stock:RELIANCE': json(candleDays('stock:RELIANCE', [{ date: OLD }])),
        [`GET ${futuresPath('RELIANCE')}`]: json({ items: [], next_cursor: null, total: 0 }),
      }),
    )
    await screen.findByRole('option', { name: new RegExp(`^${OLD}`) })
    expect(dayTexts()).toEqual(['choose one', `${DAY} (seconds)`, `${OLD} (minute candles)`])
  })

  it("reads no candle days for a replay opened from a run, which watches the run's own seconds", async () => {
    const run = {
      id: 'run1',
      name: 'straddle Oct',
      strategy: { id: 's1', name: 'straddle', version: 2 },
      date_from: '2026-10-19',
      date_to: DAY,
      fill_model: 'next_touch',
      fill_delay_seconds: 1,
      capital_paise: null,
      include_untrusted_days: false,
      status: 'done',
      current_adjustment_id: null,
      days_done: 7,
      days_total: 7,
      shared_by: null,
      error: null,
      job: null,
    }
    const { sent } = renderAt(`/replay?date=${DAY}&underlying=NIFTY&run=run1`, candleRoutes({ ...PICKING, 'GET /api/v1/runs/run1': json(run) }))
    await screen.findByText(/Attaches the run's strategy/)
    await screen.findByRole('option', { name: /^2026-10-28/ })
    expect(sent.filter((each) => each.path.startsWith('/api/v1/market/candle-days'))).toEqual([])
    expect(dayTexts()).toContain(DAY)
    expect(screen.queryByLabelText('Data')).not.toBeInTheDocument()
  })

  it('says why a name has no candle days, as the server gives it', async () => {
    const reason = { code: 'unclassified', message: 'NIFTY has no exchange classified, so no candle folder is read' }
    renderAt('/replay?underlying=NIFTY', replayRoutes({ [CANDLE_DAYS]: json(candleDays('index:NIFTY', [], { reason })) }))
    expect(await screen.findByText(`No minute candles: ${reason.message}.`)).toBeInTheDocument()
    expect(screen.getByRole('option', { name: DAY })).toBeEnabled()
  })

  it('keeps the days as they were where the server has no candle data', async () => {
    renderAt(
      '/replay?underlying=NIFTY',
      replayRoutes({ [CANDLE_DAYS]: json({ error: { code: 'unconfigured', message: 'no candle data' } }, 422) }),
    )
    await screen.findByRole('option', { name: DAY })
    expect(dayTexts()).toEqual(['choose one', DAY, '2026-10-28 (not stored yet, slower)', '2026-08-20 (axis untrusted, left out)'])
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says the candle days could not be read when the read fails, and still offers the archive\'s', async () => {
    renderAt(
      '/replay?underlying=NIFTY',
      replayRoutes({ [CANDLE_DAYS]: json({ error: { code: 'internal', message: 'the candle folder failed' } }, 500) }),
    )
    expect(await screen.findByRole('alert')).toHaveTextContent('the candle folder failed')
    expect(screen.getByRole('option', { name: DAY })).toBeEnabled()
  })
})
