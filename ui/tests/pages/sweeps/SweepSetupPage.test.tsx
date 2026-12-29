import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { CATALOGUE } from '../../builder/catalogue'
import { changes, json } from '../admin/serve'
import { EQUITY_LEG, RANGE, strategyRoutes, withInstrument } from '../runs/setupFixtures'
import { CLOSED, renderAt } from '../../support/routed'
import { PARAMETERS } from './fixtures'

const SETUP = '/sweeps/new?strategy=s1&version=1'
const LIFETIME = 'GET /api/v1/sweeps?strategy_id=s1&limit=1'
const CREATED = { sweep_id: 'w1', trials_total: 18, job_id: 'j1', starts_after_ts: null }
const OBJECTIVES = [
  'net_pnl',
  'gross_pnl',
  'net_pnl_per_lot',
  'win_rate',
  'payoff_ratio',
  'profit_factor',
  'expectancy_trade',
  'expectancy_day',
  'sqn',
  'avg_day',
  'win_days_share',
  'max_drawdown',
  'max_drawdown_trading_days',
  'max_drawdown_calendar_days',
  'intraday_max_drawdown',
  'sharpe',
  'sharpe_lo',
  'sortino',
  'calmar',
  'omega_0',
  'gain_to_pain',
  'recovery_factor',
  'ulcer_performance',
  'ulcer_index',
  'psr_0',
]

function routes(spec: object = { parameters: PARAMETERS }) {
  return {
    ...strategyRoutes(spec),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    [LIFETIME]: json({ items: [{ lifetime_trials: 42 }], next_cursor: null, total: 1 }),
    'POST /api/v1/sweeps': json(CREATED, 202),
    'POST /api/v1/sweeps/walk-forward': json(CREATED, 202),
  }
}

async function ready() {
  await screen.findByRole('table', { name: 'The parameters' })
  await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
  await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
}

function sweepRequests(sent: ReturnType<typeof renderAt>['sent']) {
  return changes(sent).filter((each) => each.path.startsWith('/api/v1/sweeps'))
}

const BOTH_HELD = {
  ...CATALOGUE,
  underlyings: CATALOGUE.underlyings.map((entry) =>
    entry.name === 'NIFTY' ? { ...entry, sources: ['seconds', 'minutes'], minute_instruments: ['options'] } : entry,
  ),
}

async function chooseCandles() {
  await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '15m')
  await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'high_first')
  await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '0')
  await userEvent.selectOptions(screen.getByLabelText('IV form'), 'black76_frames')
}

describe('the sweep form', () => {
  it('offers only declared parameters, each with the values it will take', async () => {
    const legged = {
      parameters: PARAMETERS,
      legs: [{ instrument: { type: 'option', side: 'CE' }, lots: 1, risk: { stop: { kind: 'pct', value: 25 } } }],
      filters: { dte: [0, 1], weekdays: null, vix: null, excluded_dates: null },
    }
    const { sent } = renderAt(SETUP, routes(legged))
    const table = await screen.findByRole('table', { name: 'The parameters' })
    const rows = within(table).getAllByRole('row').slice(1)
    expect(rows.map((row) => within(row).getAllByRole('cell').map((cell) => cell.textContent))).toEqual([
      ['sl_pct', '25', '15, 20, 25, 30, 35, 40'],
      ['entry_time', '09:20:00', '09:20:00, 09:30:00, 09:45:00'],
      ['lots', '1', 'fixed at 1'],
    ])
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    const body = sweepRequests(sent)[0].body as Record<string, unknown>
    expect(Object.keys(body).filter((key) => /param|path|spec|filters|legs/.test(key))).toEqual([])
  })

  it('offers nothing under filters or slippage for an intraday strategy, and says why', async () => {
    renderAt(
      SETUP,
      routes({
        parameters: { ...PARAMETERS, slip: { value: 0.5, sweep: { values: [0.1, 0.5] } } },
        slippage: { pct_of_premium: { param: 'slip' } },
      }),
    )
    const table = await screen.findByRole('table', { name: 'The parameters' })
    expect(within(table).queryByRole('cell', { name: 'slip' })).not.toBeInTheDocument()
    expect(screen.getByText("Not swept, adjusted on a trial's result instead: slip")).toBeInTheDocument()
    expect(screen.getByRole('status', { name: 'Trial count' })).toHaveTextContent('18 trials')
  })

  it('says a strategy with no parameter has nothing to sweep', async () => {
    renderAt(SETUP, routes({ parameters: {} }))
    expect(await screen.findByText('This strategy declares no parameters, and a sweep varies only those')).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
    expect(screen.getByRole('list', { name: 'Why the sweep cannot start' })).toHaveTextContent(
      'No parameter takes more than one value, so there is nothing to sweep',
    )
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('offers exactly the metrics analytics-plan §2 marks as objectives, and chooses none', async () => {
    renderAt(SETUP, routes())
    const objective = await screen.findByLabelText('Objective')
    expect(objective).toHaveValue('')
    const values = within(objective).getAllByRole('option').map((option) => option.getAttribute('value'))
    expect(values).toEqual(['', ...OBJECTIVES])
    expect(within(objective).getByRole('option', { name: 'Net P&L, maximise' })).toBeInTheDocument()
    expect(within(objective).getByRole('option', { name: 'Maximum drawdown, minimise' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('counts the trials live as the search changes', async () => {
    renderAt(SETUP, routes())
    const count = await screen.findByRole('status', { name: 'Trial count' })
    expect(count).toHaveTextContent('18 trials')
    await userEvent.click(screen.getByRole('radio', { name: 'random' }))
    expect(count).toHaveTextContent('18 combinations to draw from')
    await userEvent.type(screen.getByLabelText('Samples'), '5')
    expect(count).toHaveTextContent('5 trials, drawn from 18 combinations')
  })

  it("posts a grid sweep with the run's fields and returns to the jobs", async () => {
    const { sent, router } = renderAt(SETUP, routes())
    await ready()
    await userEvent.type(screen.getByLabelText('Capital, ₹'), '500000')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(sweepRequests(sent)).toEqual([
      {
        method: 'POST',
        path: '/api/v1/sweeps',
        csrf: 'the-csrf',
        body: {
          strategy_id: 's1',
          strategy_version: 1,
          name: 'straddle sweep, 2026-10-19 to 2026-10-28',
          kind: 'grid',
          objective: 'net_pnl',
          date_from: '2026-10-19',
          date_to: '2026-10-28',
          data_mode: 'per_second',
          bar_timeframe: null,
          fill_model: 'next_touch',
          fill_delay_seconds: 1,
          capital_paise: 50000000,
          brokerage_plan_id: null,
          include_untrusted_days: false,
        },
      },
    ])
  })

  it('posts Minutes on candles alone, with no fill model or delay, and offers no Both', async () => {
    const { sent } = renderAt(SETUP, { ...routes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(BOTH_HELD) })
    await ready()
    expect(screen.queryByRole('radio', { name: /^Both/ })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    expect(screen.queryByRole('radiogroup', { name: 'Fill model' })).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Fill delay, seconds')).not.toBeInTheDocument()
    await chooseCandles()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    expect(sweepRequests(sent)[0].body).toMatchObject({
      data_mode: 'ohlc',
      bar_timeframe: '15m',
      fill_model: 'next_bar_open',
      fill_delay_seconds: null,
      candles: { path: 'high_first', slippage_paise: 0, iv: 'black76_frames', delta: 'black76', entry_iv: 'own' },
    })
  })

  it('posts Minutes as a hybrid sweep, minutes first, when asked to run the archive\'s own days too', async () => {
    const { sent } = renderAt(SETUP, { ...routes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(BOTH_HELD) })
    await ready()
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Run the days only the archive holds too, per second' }))
    expect(screen.getByRole('group', { name: 'Per second: the days only the archive holds' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    await chooseCandles()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    expect(sweepRequests(sent)[0].body).toMatchObject({
      data_mode: 'hybrid',
      bar_timeframe: '15m',
      fill_model: 'next_touch',
      fill_delay_seconds: 1,
      candles: { path: 'high_first', slippage_paise: 0, iv: 'black76_frames', delta: 'black76', entry_iv: 'own', prefer: 'minutes' },
    })
  })

  it('posts Seconds per second, asking no candle field, unless the candles\' own days are asked for', async () => {
    const { sent } = renderAt(SETUP, { ...routes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(BOTH_HELD) })
    await ready()
    expect(screen.getByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' })).not.toBeChecked()
    expect(screen.queryByLabelText('Bar timeframe')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    expect(sweepRequests(sent)[0].body).toMatchObject({ data_mode: 'per_second', bar_timeframe: null })
    expect(sweepRequests(sent)[0].body).not.toHaveProperty('candles')
  })

  it('posts Seconds as a hybrid sweep, seconds first, once asked and the candle fields are chosen', async () => {
    const { sent } = renderAt(SETUP, { ...routes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(BOTH_HELD) })
    await ready()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' }))
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    await chooseCandles()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    expect(sweepRequests(sent)[0].body).toMatchObject({
      data_mode: 'hybrid',
      bar_timeframe: '15m',
      fill_model: 'next_touch',
      candles: { path: 'high_first', slippage_paise: 0, iv: 'black76_frames', delta: 'black76', entry_iv: 'own', prefer: 'seconds' },
    })
  })

  it('posts a random sweep with its samples and seed', async () => {
    const { sent } = renderAt(SETUP, routes())
    await screen.findByRole('table', { name: 'The parameters' })
    expect(screen.queryByLabelText('Benchmark Sharpe, annualised')).not.toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'sharpe')
    await userEvent.click(screen.getByRole('radio', { name: 'random' }))
    await userEvent.type(screen.getByLabelText('Samples'), '5')
    await userEvent.type(screen.getByLabelText('Seed, optional'), '12345')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    expect(sweepRequests(sent)[0].body).toMatchObject({ kind: 'random', samples: 5, seed: '12345', objective: 'sharpe' })
  })

  it('posts a walk-forward to its own route with its windows and its groups for PBO and CPCV', async () => {
    const { sent } = renderAt(SETUP, routes())
    await ready()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Walk-forward' }))
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    await userEvent.type(screen.getByLabelText('In-sample days'), '4')
    await userEvent.type(screen.getByLabelText('Out-of-sample days'), '2')
    await userEvent.type(screen.getByLabelText('Step days'), '1')
    await userEvent.click(screen.getByRole('radio', { name: 'anchored' }))
    await userEvent.type(screen.getByLabelText('Groups for PBO and CPCV, optional'), '2')
    expect(screen.getByRole('status', { name: 'Trial count' })).toHaveTextContent(
      '18 trials in each of 2 windows, each best run once out of sample: 38 trials',
    )
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    expect(sweepRequests(sent)[0]).toMatchObject({
      path: '/api/v1/sweeps/walk-forward',
      body: {
        kind: 'grid',
        split: { in_sample_days: 4, out_of_sample_days: 2, anchored: true, step_days: 1 },
        cpcv_groups: 2,
      },
    })
  })

  it("warns with the strategy's lifetime trial count that the deflated Sharpe ratio counts every trial", async () => {
    renderAt(SETUP, routes())
    expect(
      await screen.findByText('This strategy has 42 trials in its lifetime; the deflated Sharpe ratio will count every one, and these too'),
    ).toBeInTheDocument()
  })

  it('says one lifetime trial in the singular', async () => {
    renderAt(SETUP, { ...routes(), [LIFETIME]: json({ items: [{ lifetime_trials: 1 }], next_cursor: null, total: 1 }) })
    expect(
      await screen.findByText('This strategy has 1 trial in its lifetime; the deflated Sharpe ratio will count every one, and these too'),
    ).toBeInTheDocument()
  })

  it('says the lifetime count is unknown rather than zero when no sweep gives it', async () => {
    const { [LIFETIME]: _, ...unserved } = routes()
    renderAt(SETUP, unserved)
    expect(
      await screen.findByText("This strategy's lifetime trial count is not known yet; the deflated Sharpe ratio will count every trial"),
    ).toBeInTheDocument()
  })

  it('with the hold off, says nothing of the close while the session is open', async () => {
    renderAt(SETUP, {
      ...routes(),
      'GET /api/v1/market/status': json({ ...CLOSED, session_open: true, closes_ts: Date.UTC(2026, 9, 30, 10, 10) }),
    })
    await ready()
    expect(screen.getByText('Applied after the run, changeable on the result')).toBeInTheDocument()
    expect(screen.queryByText(/the sweep starts after the close/)).not.toBeInTheDocument()
  })

  it("with the hold on, shows a refusal's reasons, the session's wait, and the base view", async () => {
    renderAt(SETUP, {
      ...routes(),
      'GET /api/v1/market/status': json({
        ...CLOSED,
        session_open: true,
        hold_on: true,
        work_held: true,
        closes_ts: Date.UTC(2026, 9, 30, 10, 10),
      }),
      'POST /api/v1/sweeps': json({ error: { code: 'too_large', message: 'the sweep has more trials than the limit' } }, 413),
    })
    await ready()
    expect(screen.getByText('The market is open: the sweep starts after the close, 15:40')).toBeInTheDocument()
    expect(screen.getByText('Applied after the run, changeable on the result')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('the sweep has more trials than the limit')
  })

  it('turns Start off with the reasons for a range the catalogue cannot back', async () => {
    const refused = structuredClone(CATALOGUE)
    const reason = { code: 'no_days', instrument: 'options', message: 'the archive holds no options day of NIFTY' }
    Object.assign(refused.underlyings[1].instruments[1], { backtestable: false, reasons: [reason] })
    renderAt(SETUP, { ...routes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(refused) })
    await screen.findByRole('table', { name: 'The parameters' })
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
    expect(await screen.findByRole('list', { name: 'Why the range cannot be backtested' })).toHaveTextContent(reason.message)
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('asks the DTE question as a run does', async () => {
    const catalogue = withInstrument('RELIANCE', { instrument: 'equity', source: 'STOCKS' })
    const spec = {
      parameters: PARAMETERS,
      underlying: { type: 'stock', symbol: 'RELIANCE' },
      legs: [EQUITY_LEG],
      filters: { dte: [0], weekdays: null, vix: null, excluded_dates: null },
    }
    const { sent } = renderAt(SETUP, {
      ...routes(spec),
      'GET /api/v1/market/underlyings': json(catalogue),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(catalogue),
    })
    await screen.findByRole('table', { name: 'The parameters' })
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
    await screen.findByText('RELIANCE equity: 7 days in the range')
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    await userEvent.click(screen.getByRole('button', { name: 'Continue without the DTE filter' }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sweepRequests(sent)).toHaveLength(1))
    expect(sweepRequests(sent)[0].body).toMatchObject({ accepted_warnings: ['W_DTE_NO_EXPIRY'] })
  })

  it('asks for a strategy when it came with none', async () => {
    const { router } = renderAt('/sweeps/new', {
      ...routes(),
      'GET /api/v1/strategies?limit=500': json({
        items: [{ id: 's1', name: 'straddle', latest_version: 1, updated_ts: 0, runs: 0 }],
        next_cursor: null,
        total: 1,
      }),
    })
    await userEvent.selectOptions(await screen.findByLabelText('Strategy'), await screen.findByRole('option', { name: 'straddle' }))
    await waitFor(() => expect(router.state.location.search).toMatchObject({ strategy: 's1' }))
    expect(router.state.location.pathname).toBe('/sweeps/new')
  })

  it('posts a sweep that leaves special sessions out', async () => {
    const { sent, router } = renderAt(SETUP, routes())
    await ready()
    await userEvent.selectOptions(screen.getByLabelText('Special sessions'), 'leave_out')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(sweepRequests(sent)[0].body).toMatchObject({ special_sessions: 'leave_out' })
  })
})
