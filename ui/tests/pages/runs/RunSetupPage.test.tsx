import { fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { Catalogue } from '../../../src/api/types'
import { CATALOGUE } from '../../builder/catalogue'
import { changes, json } from '../admin/serve'
import { CLOSED, renderAt, signedIn } from '../../support/routed'

const SETUP = '/runs/new?strategy=s1&version=1'
const RANGE = '?from=2026-10-19&to=2026-10-28'

const STRATEGY = {
  'GET /api/v1/strategies/s1': json({ id: 's1', name: 'straddle', latest_version: 1, versions: [] }),
  'GET /api/v1/strategies/s1/versions/1': json({
    version: 1,
    spec: {
      underlying: { type: 'index', name: 'NIFTY' },
      strategy_type: { type: 'intraday' },
      legs: [{ instrument: { type: 'option', side: 'CE' } }],
      filters: { dte: [0, 1, 2], weekdays: ['mon', 'tue'], vix: { op: 'below', value_x100: 1800, at: 'entry' } },
      slippage: { pct_of_premium: 0.5 },
    },
  }),
  'GET /api/v1/market/underlyings': json(CATALOGUE),
}

function narrowed(change: (catalogue: Catalogue) => void) {
  const copy: Catalogue = structuredClone(CATALOGUE)
  change(copy)
  return copy
}

const NO_DAYS = {
  code: 'no_days',
  instrument: 'options',
  message: 'the archive holds no options day of NIFTY from 2025-01-01 to 2025-01-31',
}

const PLAN = {
  id: 7,
  name: 'the flat plan',
  instrument_kind: 'index_option',
  per_order_paise: 2000,
  pct: null,
  pct_ppb: null,
  cap_paise: null,
  effective_from: '2026-01-01',
  source: 'entered by e2e-admin',
  verified: false,
  verified_ts: null,
  note: '',
}

const BENCHMARK_NOTE =
  "Optional. The yearly Sharpe ratio the strategy has to beat, worked as the run's Sharpe is: daily net P&L on the capital, less the risk-free rate where one is entered, over a year of sessions. Without it, and without capital, the results say what they need. It changes no fill or P&L, and it stays as set once the run starts."

describe('run setup', () => {
  it("fills the range from the catalogue, shows the base view, and starts the run with the setup's fields", async () => {
    const { sent, router } = renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    expect(await screen.findByText('NIFTY options: 7 days in the range, 7 with a trusted axis')).toBeInTheDocument()
    expect(screen.getByLabelText('From')).toHaveValue('2026-10-19')
    expect(screen.getByText('DTE 0, 1, 2; mon, tue; VIX below 18.00 at the entry; slippage 0.5% of premium')).toBeInTheDocument()
    expect(screen.getByText('No capital: P&L-only metrics')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Capital, ₹'), '500000')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: '/api/v1/runs',
        csrf: 'the-csrf',
        body: {
          strategy_id: 's1',
          strategy_version: 1,
          name: 'straddle, 2026-10-19 to 2026-10-28',
          date_from: '2026-10-19',
          date_to: '2026-10-28',
          data_mode: 'per_second',
          bar_timeframe: null,
          fill_model: 'next_touch',
          fill_delay_seconds: 1,
          capital_paise: 50000000,
          brokerage_plan_id: null,
          include_untrusted_days: false,
          benchmark_sharpe: null,
        },
      },
    ])
  })

  it('starts the run with the benchmark typed, saying plainly what it is', async () => {
    const { sent, router } = renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    expect(screen.getByText(BENCHMARK_NOTE)).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Benchmark Sharpe, annualised'), '1.5')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)[0].body).toMatchObject({ benchmark_sharpe: 1.5 })
  })

  it('turns Start off for a benchmark that is not a number, and on again without one', async () => {
    renderAt(SETUP, { ...STRATEGY, [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    const field = screen.getByLabelText('Benchmark Sharpe, annualised')
    await userEvent.type(field, 'high')
    expect(screen.getByText('The benchmark is a number, such as 1.5')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    await userEvent.clear(field)
    expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled()
  })

  it.each([
    ["the same second's bid or ask, optimistic", 'same_touch'],
    ["the second's last traded price, the most optimistic", 'ltp'],
  ])('starts the run under the fill model chosen: %s', async (label, model) => {
    const { sent, router } = renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('radio', { name: label }))
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)[0].body).toMatchObject({ fill_model: model })
  })

  it('turns Start off with the reasons for a range the catalogue cannot back', async () => {
    const empty = narrowed((catalogue) => {
      const options = catalogue.underlyings[1].instruments[1]
      Object.assign(options, { days: 0, trusted_days: 0, backtestable: false, reasons: [NO_DAYS] })
    })
    renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/market/underlyings?from=2025-01-01&to=2025-01-31': json(empty),
    })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2025-01-01' } })
    fireEvent.change(screen.getByLabelText('To'), { target: { value: '2025-01-31' } })
    const reasons = await screen.findByRole('list', { name: 'Why the range cannot be backtested' })
    await waitFor(() => expect(reasons).toHaveTextContent(NO_DAYS.message))
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('lists the untrusted days left out and includes them only when asked', async () => {
    const untrusted = narrowed((catalogue) => {
      catalogue.underlyings[1].untrusted_days = ['2026-10-20']
    })
    const { sent } = renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(untrusted),
      [`GET /api/v1/market/underlyings${RANGE}&include_untrusted_days=true`]: json(untrusted),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    expect(await screen.findByText('Left out, their strike axis may be wrong: 2026-10-20')).toBeInTheDocument()
    expect(screen.getByLabelText('Include them')).not.toBeChecked()
    await userEvent.click(screen.getByLabelText('Include them'))
    await userEvent.type(screen.getByLabelText('Run name'), 'with the untrusted day')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ name: 'with the untrusted day', include_untrusted_days: true })
  })

  it('with the hold off, says nothing of the close while the session is open', async () => {
    renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/market/status': json({ ...CLOSED, session_open: true, closes_ts: Date.UTC(2026, 9, 30, 10, 10) }),
    })
    expect(await screen.findByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
    expect(screen.queryByText(/the run starts after the close/)).not.toBeInTheDocument()
  })

  it('with the hold on, says during the session that the run starts after the close, and offers only what is built', async () => {
    renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/market/status': json({
        ...CLOSED,
        session_open: true,
        hold_on: true,
        work_held: true,
        closes_ts: Date.UTC(2026, 9, 30, 10, 10),
      }),
    })
    expect(await screen.findByText('The market is open: the run starts after the close, 15:40')).toBeInTheDocument()
    expect(screen.getByRole('radio', { name: 'ohlc: no candle data yet' })).toBeDisabled()
    expect(screen.getByRole('radio', { name: 'hybrid: no candle data yet' })).toBeDisabled()
    expect(screen.getByRole('radio', { name: 'next_bar_open: no candle data yet' })).toBeDisabled()
    expect(screen.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
  })

  it("shows a refused run's reasons and offers the admin's brokerage plans", async () => {
    renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/brokerage-plans': json({
        items: [{ id: 4, name: 'flat 20', instrument_kind: 'index_option', effective_from: '2026-01-01' }],
      }),
      'POST /api/v1/runs': json(
        { error: { code: 'not_backtestable', message: 'the catalogue cannot back NIFTY over the range asked', details: [NO_DAYS] } },
        422,
      ),
    })
    const plan = await screen.findByRole('option', { name: 'flat 20, index_option, from 2026-01-01' })
    await userEvent.selectOptions(screen.getByLabelText('Brokerage plan'), plan)
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    const alert = await screen.findByRole('alert')
    expect(alert).toHaveTextContent('the catalogue cannot back NIFTY over the range asked')
    expect(alert).toHaveTextContent(NO_DAYS.message)
  })

  it('offers a user who is not the admin the brokerage plans, read from their own route (ACC-6)', async () => {
    const { sent } = renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/auth/me': signedIn('user'),
      'GET /api/v1/brokerage-plans': json({ items: [PLAN] }),
    })
    expect(await screen.findByRole('option', { name: /the flat plan/ })).toBeInTheDocument()
    expect(sent.some((each) => each.path.includes('/admin/'))).toBe(false)
  })

  it('starts the run leaving special sessions out when asked, and says what that means', async () => {
    const { sent, router } = renderAt(SETUP, {
      ...STRATEGY,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    const choice = screen.getByLabelText('Special sessions')
    expect(choice).toHaveValue('include')
    expect(screen.getByText(/a day the admin entered with hours of its own, such as Muhurat/)).toBeInTheDocument()
    await userEvent.selectOptions(choice, 'leave_out')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)[0].body).toMatchObject({ special_sessions: 'leave_out' })
  })
})
