import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { state, stubFrames } from './fixtures'
import { DAY, PATH, SESSION, UNHELD_SESSION, pressWatch, replayRoutes, watch } from './page'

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

const STRATEGIES = {
  items: [{ id: 's1', name: 'straddle', latest_version: 3, updated_ts: 0, runs: 1, underlyings: ['NIFTY'] }],
  next_cursor: null,
  total: 1,
}
const DETAIL = {
  id: 's1',
  name: 'straddle',
  latest_version: 3,
  versions: [3, 2, 1].map((version) => ({ version, created_ts: 0, underlying: 'NIFTY' })),
}
const RUN = {
  id: 'run1',
  name: 'straddle Oct',
  strategy: { id: 's1', name: 'straddle', version: 2 },
  date_from: '2026-10-19',
  date_to: '2026-10-29',
  fill_model: 'next_touch',
  fill_delay_seconds: 5,
  capital_paise: 50_000_000,
  status: 'done',
  current_adjustment_id: null,
  days_done: 7,
  days_total: 7,
  shared_by: null,
  error: null,
  job: null,
}
const HELD = { 'GET /api/v1/market/status': json(SESSION) }
const PICKING = {
  'GET /api/v1/strategies?limit=500': json(STRATEGIES),
  'GET /api/v1/strategies/s1': json(DETAIL),
}
const RUN_PATH = `${PATH}&run=run1`
const WITH_RUN = { 'GET /api/v1/runs/run1': json(RUN) }

async function strategyOption() {
  return screen.findByRole('option', { name: 'straddle (NIFTY)' })
}

describe('a strategy in the replay', () => {
  it('attaches a chosen strategy and version with its fill model and capital', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await screen.findByRole('option', { name: /2026-10-29/ })
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 2' })
    await userEvent.selectOptions(screen.getByLabelText('Version'), '2')
    await userEvent.click(screen.getByRole('radio', { name: "the same second's bid or ask, optimistic" }))
    await userEvent.type(screen.getByLabelText('Capital, ₹'), '500000')
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toEqual({
      date: DAY,
      underlying: 'NIFTY',
      strategy: {
        strategy_id: 's1',
        strategy_version: 2,
        fill_model: 'same_touch',
        fill_delay_seconds: 0,
        capital_paise: 50_000_000,
      },
    })
    expect(screen.getByText(`Watching ${DAY}, NIFTY, with straddle, version 2`)).toBeInTheDocument()
  })

  it('delays the fills of a chosen strategy by whole seconds, 0 being the same touch', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 3' })
    const delay = screen.getByLabelText('Fill delay, seconds')
    expect(delay).toHaveValue(1)
    await userEvent.clear(delay)
    await userEvent.type(delay, '0')
    expect(screen.getByRole('radio', { name: "the same second's bid or ask, optimistic" })).toBeChecked()
    await userEvent.clear(delay)
    expect(screen.getByText('The fill delay is a whole number of seconds, 0 or more')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
    await userEvent.type(delay, '3')
    expect(screen.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toMatchObject({
      strategy: { strategy_id: 's1', strategy_version: 3, fill_model: 'next_touch', fill_delay_seconds: 3 },
    })
  })

  it('sends no delay beside the last traded price, which has none', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 3' })
    await userEvent.click(screen.getByRole('radio', { name: "the second's last traded price, the most optimistic" }))
    expect(screen.getByLabelText('Fill delay, seconds')).toBeDisabled()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toMatchObject({ strategy: { fill_model: 'ltp', fill_delay_seconds: null } })
  })

  it("shows the server's refusal of a strategy that reads what a replay does not hold", async () => {
    const message = "a replay holds a chain day alone, so this strategy's future reads nothing"
    renderAt(PATH, replayRoutes({ ...PICKING, 'POST /api/v1/replays': json({ error: { code: 'unconfigured', message } }, 422) }))
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 3' })
    await pressWatch()
    expect(await screen.findByRole('alert')).toHaveTextContent(message)
    expect(screen.queryByRole('timer', { name: 'Replay clock' })).not.toBeInTheDocument()
  })

  it('takes the latest version unless another is chosen, and no capital as none', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 3' })
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toMatchObject({
      strategy: {
        strategy_id: 's1',
        strategy_version: 3,
        fill_model: 'next_touch',
        fill_delay_seconds: 1,
        capital_paise: null,
      },
    })
  })

  it('refuses a capital that is not a sum of rupees before asking the server', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 3' })
    await userEvent.type(screen.getByLabelText('Capital, ₹'), 'lots')
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
    expect(screen.getByText('Capital must be a sum of rupees')).toBeInTheDocument()
    expect(changes(sent)).toEqual([])
  })

  it('with the hold off, attaches a strategy while the session is open', async () => {
    renderAt(PATH, replayRoutes({ ...PICKING, 'GET /api/v1/market/status': json(UNHELD_SESSION) }))
    await strategyOption()
    await waitFor(() => expect(screen.getByLabelText('Strategy')).toBeEnabled())
    expect(screen.queryByText(/can be attached again/)).not.toBeInTheDocument()
  })

  it('with the hold on, disables the strategy picker during the session, with the time it opens again', async () => {
    renderAt(PATH, replayRoutes({ ...PICKING, ...HELD }))
    await screen.findByText('A strategy can be attached again at the close, 15:40. The day can be watched without one.')
    expect(screen.getByLabelText('Strategy')).toBeDisabled()
    expect(await screen.findByRole('button', { name: 'Watch the day' })).toBeEnabled()
  })

  it('keeps the picker disabled until the market status is known', async () => {
    renderAt(
      PATH,
      replayRoutes({ ...PICKING, 'GET /api/v1/market/status': json({ error: { code: 'internal', message: 'down' } }, 500) }),
    )
    await strategyOption()
    expect(screen.getByLabelText('Strategy')).toBeDisabled()
  })

  it('watches the day without a strategy during the session', async () => {
    const { sent } = await watch(PATH, replayRoutes({ ...PICKING, ...HELD }))
    expect(changes(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY' })
  })

  it('says 409 market_open plainly', async () => {
    const { sent } = renderAt(
      PATH,
      replayRoutes({
        ...PICKING,
        'POST /api/v1/replays': json({ error: { code: 'market_open', message: 'market_open', details: [] } }, 409),
      }),
    )
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 3' })
    await pressWatch()
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'The market is open, so a strategy cannot be attached until the close. The day can still be watched without one.',
    )
    expect(changes(sent)).toHaveLength(1)
    expect(screen.queryByRole('timer', { name: 'Replay clock' })).not.toBeInTheDocument()
  })

  it('stops a replay with a strategy at the open, with the message of the error event', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    act(() => {
      stream.send('state', state(3))
      frames.run()
    })
    expect(screen.getByRole('button', { name: 'Pause' })).toBeInTheDocument()
    act(() => {
      stream.send('error', {
        error: { code: 'market_open', message: 'The market has opened: this replay stops until the close, 15:40' },
      })
      frames.run()
    })
    expect(screen.getByRole('alert')).toHaveTextContent('The market has opened: this replay stops until the close, 15:40')
    expect(screen.getByRole('button', { name: 'Play' })).toBeInTheDocument()
  })

  it("attaches a run's strategy, version and fill delay outside the session, so the replay is its run's", async () => {
    const { sent } = renderAt(RUN_PATH, replayRoutes(WITH_RUN))
    await screen.findByText("Attaches the run's strategy: straddle, version 2")
    await pressWatch()
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({
      date: DAY,
      underlying: 'NIFTY',
      strategy: {
        strategy_id: 's1',
        strategy_version: 2,
        fill_model: 'next_touch',
        fill_delay_seconds: 5,
        capital_paise: 50_000_000,
      },
    })
    expect(await screen.findByText(`Watching ${DAY}, NIFTY, with straddle, version 2`)).toBeInTheDocument()
  })

  it("watches without a run's strategy during the session, and says so", async () => {
    const { sent } = renderAt(RUN_PATH, replayRoutes({ ...WITH_RUN, ...HELD }))
    await screen.findByText(
      "The run's strategy, straddle version 2, stays off until the close, 15:40. The day can be watched without it.",
    )
    await pressWatch()
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ date: DAY, underlying: 'NIFTY' })
  })

  it('will not open a day for a run it could not read outside the session', async () => {
    renderAt(RUN_PATH, replayRoutes())
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
  })

  it('shows positions and P&L only with a strategy attached', async () => {
    renderAt(PATH, replayRoutes(PICKING))
    await strategyOption()
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    await screen.findByRole('option', { name: 'version 3' })
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(screen.getByRole('table', { name: 'Positions' })).toBeInTheDocument()
  })

  it('says a day watched with no strategy holds no positions', async () => {
    await watch()
    expect(screen.getByText('No strategy is attached, so there are no positions or P&L.')).toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Positions' })).not.toBeInTheDocument()
  })
})
