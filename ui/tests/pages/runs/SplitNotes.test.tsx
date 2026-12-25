import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt, signedIn } from '../../support/routed'
import { json } from '../admin/serve'
import { PARAMETERS } from '../sweeps/fixtures'
import { FUTURE_LEG, SETUP, strategyRoutes } from './setupFixtures'
import { BONUS, withSplits } from './splitFixtures'

const STOCK = { underlying: { type: 'stock', symbol: 'RELIANCE' }, legs: [FUTURE_LEG] }
const DAY = '?from=2026-10-28&to=2026-10-28'
const CATALOGUE = withSplits([{ ...BONUS, first_day: '2026-10-29' }])
const PUT_BACK =
  "Before its 1:1 bonus of 2026-10-29, RELIANCE's share prices on minute candles are put back as they traded; the days of the contract month it falls in are left out until then. A few other days can be left out too, where the prices do not show their scale; the result names each."

const MARKET = {
  'GET /api/v1/market/underlyings': json(CATALOGUE),
  [`GET /api/v1/market/underlyings${DAY}`]: json(CATALOGUE),
}

describe('a split in the range is named before the run', () => {
  it('in run setup', async () => {
    renderAt(SETUP, { ...strategyRoutes(STOCK), ...MARKET })
    expect(await screen.findByText(PUT_BACK)).toBeInTheDocument()
  })

  it('in sweep setup', async () => {
    renderAt('/sweeps/new?strategy=s1&version=1', {
      ...strategyRoutes({ ...STOCK, parameters: PARAMETERS }),
      ...MARKET,
      'GET /api/v1/sweeps?strategy_id=s1&limit=1': json({ items: [], next_cursor: null, total: 0 }),
    })
    expect(await screen.findByText(PUT_BACK)).toBeInTheDocument()
  })

  it('in the hold-out form, for the hold-out dates', async () => {
    const strategy = 'GET /api/v1/strategies/s1'
    const versions = [{ version: 1, created_ts: 0 }]
    renderAt('/strategies/s1', {
      'GET /api/v1/auth/me': signedIn('user'),
      ...strategyRoutes(STOCK),
      ...MARKET,
      [strategy]: json({ id: 's1', name: 'the future', description: null, latest_version: 1, archived: false, versions, copied_from: null }),
      [`${strategy}/holdout`]: json({
        holdout_id: 'h1',
        from_date: '2026-10-28',
        to_date: '2026-10-28',
        locked_ts: 0,
        spent_ts: null,
        spent_run_id: null,
      }),
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
    const panel = within(await screen.findByRole('group', { name: 'Hold-out' }))
    expect(await panel.findByText(PUT_BACK)).toBeInTheDocument()
  })
})
