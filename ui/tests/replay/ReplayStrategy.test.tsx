import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { state, stubFrames } from './fixtures'
import { DAY, PATH, PICKING, SESSION, UNHELD_SESSION, openedReply, pickTheStraddle, pressWatch, replayRoutes, sender, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const RUN = {
  id: 'run1',
  name: 'straddle Oct',
  strategy: { id: 's1', name: 'straddle', version: 2 },
  date_from: '2026-10-19',
  date_to: '2026-10-29',
  fill_model: 'next_touch',
  fill_delay_seconds: 5,
  capital_paise: 50_000_000,
  include_untrusted_days: true,
  status: 'done',
  current_adjustment_id: null,
  days_done: 7,
  days_total: 7,
  shared_by: null,
  error: null,
  job: null,
}
const HELD = { 'GET /api/v1/market/status': json(SESSION) }
const RUN_PATH = `${PATH}&run=run1`
const WITH_RUN = { 'GET /api/v1/runs/run1': json(RUN) }

async function strategyOption() {
  return screen.findByRole('option', { name: 'straddle (NIFTY)' })
}

async function fillsAt(model: string) {
  await userEvent.selectOptions(screen.getByLabelText('Fills at'), model)
}

function chosenModel() {
  return screen.getByLabelText<HTMLSelectElement>('Fills at').selectedOptions[0].textContent
}

describe('a strategy in the replay', () => {
  it('attaches a chosen strategy and version with its fill model and capital', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await screen.findByRole('option', { name: /2026-10-29/ })
    await pickTheStraddle()
    await userEvent.selectOptions(screen.getByLabelText('Version'), '2')
    await fillsAt("the same second's bid or ask, optimistic")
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
    expect(screen.getByText(`Watching ${DAY}, NIFTY, with straddle, version 2, excl. brokerage`)).toBeInTheDocument()
  })

  it('delays the fills of a chosen strategy by whole seconds, 0 being the same touch', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await pickTheStraddle()
    const delay = screen.getByLabelText('Fill delay, seconds')
    expect(delay).toHaveValue(1)
    await userEvent.clear(delay)
    await userEvent.type(delay, '0')
    expect(chosenModel()).toBe("the same second's bid or ask, optimistic")
    await userEvent.clear(delay)
    expect(screen.getByText('The fill delay is a whole number of seconds, 0 or more')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
    await userEvent.type(delay, '3')
    expect(chosenModel()).toBe("next second's bid or ask")
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toMatchObject({
      strategy: { strategy_id: 's1', strategy_version: 3, fill_model: 'next_touch', fill_delay_seconds: 3 },
    })
  })

  it('offers the three fill models, the next touch first, and says what a delay is in its title', async () => {
    renderAt(PATH, replayRoutes(PICKING))
    await pickTheStraddle()
    const models = [...screen.getByLabelText<HTMLSelectElement>('Fills at').options].map((each) => each.textContent)
    expect(models).toEqual([
      "next second's bid or ask",
      "the same second's bid or ask, optimistic",
      "the second's last traded price, the most optimistic",
    ])
    expect(chosenModel()).toBe("next second's bid or ask")
    expect(screen.getByLabelText('Fill delay, seconds').title).toMatch(/^An order decided at one second fills at the bid or ask this many seconds later/)
    await fillsAt("the second's last traded price, the most optimistic")
    expect(screen.getByLabelText('Fill delay, seconds').title).toBe('A delay is a bid-or-ask model’s.')
  })

  it('sends no delay beside the last traded price, which has none', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await pickTheStraddle()
    await fillsAt("the second's last traded price, the most optimistic")
    expect(screen.getByLabelText('Fill delay, seconds')).toBeDisabled()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toMatchObject({ strategy: { fill_model: 'ltp', fill_delay_seconds: null } })
  })

  it("shows the server's refusal of a strategy that reads what a replay does not hold", async () => {
    const message = "a replay holds a chain day alone, so this strategy's future reads nothing"
    renderAt(PATH, replayRoutes({ ...PICKING, 'POST /api/v1/replays': json({ error: { code: 'unconfigured', message } }, 422) }))
    await pickTheStraddle()
    await pressWatch()
    expect(await screen.findByRole('alert')).toHaveTextContent(message)
    expect(screen.queryByRole('timer', { name: 'Replay clock' })).not.toBeInTheDocument()
  })

  it('takes the latest version unless another is chosen, and no capital as none', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PICKING))
    await pickTheStraddle()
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
    await pickTheStraddle()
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
    await pickTheStraddle()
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
    const send = sender(stream, frames)
    send(['state', state(3)])
    expect(screen.getByRole('button', { name: 'Pause' })).toBeInTheDocument()
    send(['error', { error: { code: 'market_open', message: 'The market has opened: this replay stops until the close, 15:40' } }])
    expect(screen.getByRole('alert')).toHaveTextContent('The market has opened: this replay stops until the close, 15:40')
    expect(screen.getByRole('button', { name: 'Play' })).toBeInTheDocument()
  })

  it("attaches a run's strategy, version, fill delay and untrusted days outside the session, so the replay is its run's", async () => {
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
        include_untrusted_days: true,
      },
      run_id: 'run1',
    })
    expect(await screen.findByText(`Watching ${DAY}, NIFTY, with straddle, version 2, excl. brokerage`)).toBeInTheDocument()
    expect(screen.queryByText(/holds no day on/)).not.toBeInTheDocument()
  })

  it("says so when the run holds no day on the date the server opened", async () => {
    const outside = openedReply('r1', { run_day: { run_id: 'run1', held: false, data_source: null } })
    const { sent } = renderAt(RUN_PATH, replayRoutes({ ...WITH_RUN, 'POST /api/v1/replays': json(outside, 201) }))
    await screen.findByText("Attaches the run's strategy: straddle, version 2")
    await pressWatch()
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ run_id: 'run1' })
    expect(await screen.findByText(`The run holds no day on ${DAY}, so it opened as the picker opens a day without a run.`)).toBeInTheDocument()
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
    await pickTheStraddle()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(screen.getByRole('region', { name: 'Positions and P&L' })).toHaveTextContent('No position yet')
    expect(screen.getByRole('group', { name: 'Net so far' })).toBeInTheDocument()
  })

  it('says a day watched with no strategy holds no positions', async () => {
    await watch()
    await userEvent.click(screen.getByRole('button', { name: 'Show panel' }))
    expect(screen.getByText('No strategy is attached, so there are no positions or P&L.')).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Net so far' })).not.toBeInTheDocument()
  })

  it("attaches a run's choice to leave special sessions out", async () => {
    const leftOut = { 'GET /api/v1/runs/run1': json({ ...RUN, special_sessions: 'leave_out' }) }
    const { sent } = renderAt(RUN_PATH, replayRoutes(leftOut))
    await screen.findByText("Attaches the run's strategy: straddle, version 2")
    await pressWatch()
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ strategy: { special_sessions: 'leave_out' } })
  })
})
