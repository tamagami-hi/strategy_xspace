import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { ACCEPT_NO_DTE } from '../../../src/api/queries/runs'
import { changes, json } from '../admin/serve'
import { renderAt } from '../../support/routed'
import { EQUITY_LEG, FUTURE_LEG, SETUP, strategyRoutes, withInstrument } from './setupFixtures'

const MESSAGE = 'an equity has no expiry, so this DTE filter cannot apply; a run may continue without it'
const STOCK = { type: 'stock', symbol: 'RELIANCE' }
const FILTERS = { dte: [0, 1], weekdays: null, vix: null, excluded_dates: null }
const VALIDATE = 'POST /api/v1/strategies/validate'
const RANGE = 'GET /api/v1/market/underlyings?from=2026-10-19&to=2026-10-28'
const CATALOGUE = withInstrument('RELIANCE', { instrument: 'equity', source: 'STOCKS' })

function equityRoutes(legs: object[] = [EQUITY_LEG]) {
  return {
    ...strategyRoutes({ underlying: STOCK, legs, filters: FILTERS }),
    'GET /api/v1/market/underlyings': json(CATALOGUE),
    [RANGE]: json(CATALOGUE),
    'GET /api/v1/market/underlyings?from=2026-10-28&to=2026-10-28': json(CATALOGUE),
    [VALIDATE]: json({
      valid: true,
      warnings: [{ code: 'W_DTE_NO_EXPIRY', path: '/filters/dte', message: MESSAGE }],
      resolved: {},
    }),
    'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
  }
}

describe('run setup: a DTE filter on an equity-only strategy (SPEC-6)', () => {
  it("shows the server's warning and keeps Start off until the user continues", async () => {
    renderAt(SETUP, equityRoutes())
    expect(await screen.findByText(MESSAGE)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Continue without the DTE filter' })).toBeEnabled()
    await screen.findByText('RELIANCE equity: 7 days in the range')
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('stays off when the user stops, and says what to do instead', async () => {
    renderAt(SETUP, equityRoutes())
    await userEvent.click(await screen.findByRole('button', { name: 'Stop' }))
    expect(screen.getByText('Stopped: a new version without the DTE filter runs as it is')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('sends the acceptance only once the user continues, and says the run goes without the filter', async () => {
    const { sent } = renderAt(SETUP, equityRoutes())
    await userEvent.click(await screen.findByRole('button', { name: 'Continue without the DTE filter' }))
    expect(screen.getByText('The run goes without the DTE filter, and its results will say so')).toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent).some((each) => each.path === '/api/v1/runs')).toBe(true))
    const run = changes(sent).find((each) => each.path === '/api/v1/runs')
    expect(run?.body).toMatchObject({ [ACCEPT_NO_DTE]: true })
    expect(ACCEPT_NO_DTE).toBe('dte_filter_not_applied')
  })

  it('asks in its own words when the server cannot be asked', async () => {
    const { [VALIDATE]: _, ...routes } = equityRoutes()
    renderAt(SETUP, routes)
    expect(await screen.findByText('An equity has no expiry, so this DTE filter cannot apply')).toBeInTheDocument()
  })

  it('asks nothing of a strategy with a leg that has an expiry, and sends no acceptance', async () => {
    const { sent } = renderAt(SETUP, equityRoutes([EQUITY_LEG, FUTURE_LEG]))
    expect(await screen.findByRole('button', { name: 'Start' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Stop' })).not.toBeInTheDocument()
    expect(changes(sent).filter((each) => each.path.includes('validate'))).toEqual([])
  })
})
