import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { CATALOGUE } from '../../builder/catalogue'
import { changes, json } from '../admin/serve'
import { renderAt } from '../../support/routed'
import { FUTURE_LEG, OPTION_LEG, RANGE, SETUP, strategyRoutes, withInstrument } from './setupFixtures'

const NO_FUTURES = { code: 'no_days', instrument: 'futures', message: 'the archive holds no futures day of NIFTY from 2026-10-19 to 2026-10-28' }
const DAY = { in_store: false, seconds: 23140, expiry: null, schema_version: 2 }
const STRATEGIES = 'GET /api/v1/strategies?limit=500'
const LIST = {
  items: [{ id: 's1', name: 'straddle', latest_version: 2, updated_ts: 0, runs: 0 }],
  next_cursor: null,
  total: 1,
}

describe('run setup: the strategy', () => {
  it('asks for a strategy when it came with none, and goes on with the one chosen', async () => {
    const { router } = renderAt('/runs/new', {
      ...strategyRoutes(),
      [STRATEGIES]: json(LIST),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    })
    await userEvent.selectOptions(await screen.findByLabelText('Strategy'), await screen.findByRole('option', { name: 'straddle' }))
    await waitFor(() => expect(router.state.location.search).toMatchObject({ strategy: 's1' }))
    expect(await screen.findByRole('heading', { name: 'Run straddle, version 1' })).toBeInTheDocument()
  })

  it('offers a link to the builder when the user has no strategy', async () => {
    renderAt('/runs/new', { [STRATEGIES]: json({ items: [], next_cursor: null, total: 0 }) })
    expect(await screen.findByText('No strategy yet')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Build one' })).toHaveAttribute('href', '/strategies/new')
  })

  it('offers every version of the strategy', async () => {
    const { router } = renderAt(SETUP, {
      ...strategyRoutes(),
      'GET /api/v1/strategies/s1': json({
        id: 's1',
        name: 'straddle',
        latest_version: 2,
        versions: [{ version: 1, created_ts: 0 }, { version: 2, created_ts: 0 }],
      }),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    })
    const version = await screen.findByLabelText('Version')
    expect(version).toHaveValue('1')
    await userEvent.selectOptions(version, '2')
    await waitFor(() => expect(router.state.location.search).toMatchObject({ version: 2 }))
  })

  it('links to a sweep of the same version', async () => {
    renderAt(SETUP, { ...strategyRoutes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) })
    expect(await screen.findByRole('link', { name: 'Sweep this version instead' })).toHaveAttribute(
      'href',
      '/sweeps/new?strategy=s1&version=1',
    )
  })

  it("says why a strategy could not be read", async () => {
    renderAt('/runs/new?strategy=s9', {
      'GET /api/v1/strategies/s9': json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the database is unavailable')
  })
})

describe('run setup: the instruments', () => {
  it("shows each instrument the legs trade and turns Start off for a leg's reason", async () => {
    const catalogue = withInstrument('NIFTY', { instrument: 'futures', days: 0, backtestable: false, reasons: [NO_FUTURES] })
    renderAt(SETUP, {
      ...strategyRoutes({ legs: [OPTION_LEG, FUTURE_LEG] }),
      'GET /api/v1/market/underlyings': json(withInstrument('NIFTY', { instrument: 'futures' })),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(catalogue),
    })
    expect(await screen.findByText('NIFTY futures: 0 days in the range')).toBeInTheDocument()
    expect(screen.getByText('NIFTY options: 7 days in the range, 7 with a trusted axis')).toBeInTheDocument()
    const reasons = screen.getByRole('list', { name: 'Why the range cannot be backtested' })
    expect(reasons).toHaveTextContent(NO_FUTURES.message)
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('runs a stock future, which has no options at all', async () => {
    const { sent } = renderAt('/runs/new?strategy=s1&version=1', {
      ...strategyRoutes({ underlying: { type: 'stock', symbol: 'RELIANCE' }, legs: [FUTURE_LEG] }),
      'GET /api/v1/market/underlyings?from=2026-10-28&to=2026-10-28': json(CATALOGUE),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    expect(await screen.findByText('RELIANCE futures: 1 day in the range')).toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(sent.some((each) => each.path === '/api/v1/market/days?source=stocks')).toBe(true)
  })
})

describe('run setup: the range', () => {
  it('asks the catalogue for the range and draws the archive days on the calendar', async () => {
    renderAt(SETUP, {
      ...strategyRoutes(),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/market/days?source=index:NIFTY': json({
        days: [
          { ...DAY, date: '2026-10-19', axis_trusted: true },
          { ...DAY, date: '2026-10-20', axis_trusted: false },
        ],
      }),
    })
    expect(await screen.findByText('INDICES/NIFTY: 2 days in the archive in this range')).toBeVisible()
    await userEvent.click(screen.getByRole('button', { name: 'Show the calendar' }))
    const october = screen.getByRole('table', { name: 'October 2026' })
    expect(within(october).getByRole('cell', { name: '2026-10-19, in the archive' })).toBeInTheDocument()
    expect(within(october).getByRole('cell', { name: '2026-10-20, in the archive, strike axis untrusted' })).toBeInTheDocument()
  })

  it('still runs when the day list cannot be read, the catalogue being the authority', async () => {
    renderAt(SETUP, { ...strategyRoutes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) })
    expect(await screen.findByText("The archive's days could not be read: INDICES/NIFTY")).toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
  })

  it('says what is wrong with a reversed range without asking the catalogue', async () => {
    const { sent } = renderAt(SETUP, { ...strategyRoutes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-10-29' } })
    const reasons = await screen.findByRole('list', { name: 'Why the range cannot be backtested' })
    expect(reasons).toHaveTextContent('The first day is after the last')
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    expect(sent.some((each) => each.path.includes('from=2026-10-29'))).toBe(false)
  })

  it('shows why the catalogue refused the range', async () => {
    renderAt(SETUP, {
      ...strategyRoutes(),
      [`GET /api/v1/market/underlyings${RANGE}`]: json({ error: { code: 'unconfigured', message: 'the catalogue is not built' } }, 422),
    })
    const reasons = await screen.findByRole('list', { name: 'Why the range cannot be backtested' })
    expect(reasons).toHaveTextContent('the catalogue is not built')
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('asks the catalogue again with the untrusted days when they are included', async () => {
    const none = {
      code: 'no_trusted_days',
      instrument: 'options',
      message: 'every options day of NIFTY from 2026-10-19 to 2026-10-28 has an untrusted strike axis (row 28)',
    }
    const refused = structuredClone(CATALOGUE)
    Object.assign(refused.underlyings[1].instruments[1], { trusted_days: 0, backtestable: false, reasons: [none] })
    refused.underlyings[1].untrusted_days = ['2026-10-19']
    const included = structuredClone(CATALOGUE)
    included.underlyings[1].untrusted_days = ['2026-10-19']
    renderAt(SETUP, {
      ...strategyRoutes(),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(refused),
      [`GET /api/v1/market/underlyings${RANGE}&include_untrusted_days=true`]: json(included),
    })
    expect(await screen.findByRole('list', { name: 'Why the range cannot be backtested' })).toHaveTextContent(none.message)
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    await userEvent.click(screen.getByLabelText('Include them'))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
  })
})

describe('run setup: the rest', () => {
  it('marks an intraday base view as applied after the run', async () => {
    renderAt(SETUP, { ...strategyRoutes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) })
    expect(await screen.findByText('Applied after the run, changeable on the result')).toBeInTheDocument()
    expect(screen.getByText('every DTE; every weekday; no VIX rule; slippage unset')).toBeInTheDocument()
  })

  it.each([
    ['btst', { type: 'btst', exit_next_day_at: '09:20:00' }],
    ['positional', { type: 'positional', entry_dte: 4, exit_dte: 0, exit_at: '15:15:00' }],
  ])('says a %s filter changes only by a new version', async (_, type) => {
    renderAt(SETUP, { ...strategyRoutes({ strategy_type: type }), [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) })
    expect(await screen.findByText('Its filters run inside the test and change only by a new version')).toBeInTheDocument()
    expect(screen.queryByText('Applied after the run, changeable on the result')).not.toBeInTheDocument()
  })

  it('reads the excluded dates, a VIX origin and a slippage parameter into the base view', async () => {
    renderAt(SETUP, {
      ...strategyRoutes({
        filters: {
          dte: null,
          weekdays: null,
          vix: { op: 'above', value_x100: 1500, at: 'day_open', origin: 'BANKNIFTY' },
          excluded_dates: ['2026-10-20'],
        },
        slippage: { pct_of_premium: { param: 'slip' } },
      }),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    })
    expect(
      await screen.findByText(
        "every DTE; every weekday; VIX above 15.00 at the day's open, read from BANKNIFTY; excluding 2026-10-20; slippage from the parameter slip",
      ),
    ).toBeInTheDocument()
  })

  it("turns Start off for capital that is not a positive amount, and says so", async () => {
    renderAt(SETUP, { ...strategyRoutes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.type(screen.getByLabelText('Capital, ₹'), 'lots')
    expect(screen.getByText('Capital is a positive number of rupees')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it("shows the hold-out's dates when the range touches it", async () => {
    renderAt(SETUP, {
      ...strategyRoutes(),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'POST /api/v1/runs': json(
        {
          error: {
            code: 'holdout_locked',
            message: "the strategy's hold-out from 2026-10-25 to 2026-10-28 is locked",
            details: [{ from_date: '2026-10-25', to_date: '2026-10-28' }],
          },
        },
        409,
      ),
    })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    const alert = await screen.findByRole('alert')
    expect(alert).toHaveTextContent("the strategy's hold-out from 2026-10-25 to 2026-10-28 is locked")
    expect(alert).toHaveTextContent('The hold-out runs from 2026-10-25 to 2026-10-28: choose a range clear of it')
  })
})
