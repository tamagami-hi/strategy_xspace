import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../../src/builder/draft'
import { CATALOGUE } from '../../builder/catalogue'
import { json } from '../admin/serve'
import { PARAMETERS } from '../sweeps/fixtures'
import { renderAt, signedIn } from '../../support/routed'
import { FUTURE_LEG, OPTION_LEG, RANGE, SETUP, strategyRoutes } from './setupFixtures'

function plan(id: number, name: string, kind: string, from: string) {
  return {
    id,
    name,
    instrument_kind: kind,
    per_order_paise: 2000,
    pct: null,
    pct_ppb: null,
    cap_paise: null,
    effective_from: from,
    source: 'entered by the admin',
    verified: false,
    verified_ts: null,
    note: '',
  }
}

const PLANS = {
  'GET /api/v1/brokerage-plans': json({
    items: [plan(9, 'the late plan', 'index_option', '2026-10-22'), plan(7, 'the flat plan', 'index_option', '2026-01-01')],
  }),
}
const LATE =
  'the late plan has no row in force for index options before 2026-10-22, so brokerage, GST and every net figure read unknown from 2026-10-19 to 2026-10-21. Choose a plan in force from 2026-10-19, or none (excl. brokerage).'
const NO_ROW = /has no row/

async function choose(plan: string) {
  await screen.findByRole('option', { name: /the late plan/ })
  await userEvent.selectOptions(screen.getByLabelText('Brokerage plan'), plan)
}

describe('a brokerage plan that does not cover the range', () => {
  it('is named in run setup beside the plan, and Start still starts', async () => {
    renderAt(SETUP, { ...strategyRoutes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE), ...PLANS })
    await choose('9')
    expect(await screen.findByText(LATE)).toBeInTheDocument()
    const note = screen.getByRole('note')
    expect(note).toHaveTextContent(LATE)
    expect(note.querySelector('svg[aria-hidden="true"]')).not.toBeNull()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await choose('7')
    expect(screen.queryByText(NO_ROW)).toBeNull()
    await choose('')
    expect(screen.queryByText(NO_ROW)).toBeNull()
  })

  it('is named beside the plan when its row charges nothing an order', async () => {
    const free = { ...plan(9, 'the late plan', 'index_option', '2026-01-01'), pct: '0.00', pct_ppb: 0, cap_paise: 0 }
    renderAt(SETUP, {
      ...strategyRoutes(),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/brokerage-plans': json({ items: [free] }),
    })
    await choose('9')
    expect(
      await screen.findByText('the late plan charges ₹0.00 an order on index options: its percentage is 0'),
    ).toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
  })

  it('names a kind the strategy trades that the plan has no row for', async () => {
    renderAt(SETUP, {
      ...strategyRoutes({ legs: [OPTION_LEG, FUTURE_LEG] }),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      ...PLANS,
    })
    await choose('7')
    expect(
      await screen.findByText(
        'the flat plan has no row for index futures, so brokerage, GST and every net figure read unknown on their fills. Choose a plan in force from 2026-10-19, or none (excl. brokerage).',
      ),
    ).toBeInTheDocument()
  })

  it('is named in sweep setup', async () => {
    renderAt('/sweeps/new?strategy=s1&version=1', {
      ...strategyRoutes({ parameters: PARAMETERS }),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
      'GET /api/v1/sweeps?strategy_id=s1&limit=1': json({ items: [], next_cursor: null, total: 0 }),
      ...PLANS,
    })
    await choose('9')
    expect(await screen.findByText(LATE)).toBeInTheDocument()
  })

  it('is named in the hold-out form for the hold-out dates and the version chosen', async () => {
    const strategy = '/api/v1/strategies/s1'
    renderAt('/strategies/s1', {
      'GET /api/v1/auth/me': signedIn('user'),
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      'GET /api/v1/market/underlyings?from=2026-10-01&to=2026-10-28': json(CATALOGUE),
      [`GET ${strategy}`]: json({
        id: 's1',
        name: 'the straddle',
        description: null,
        latest_version: 1,
        archived: false,
        created_ts: 0,
        updated_ts: 0,
        versions: [{ version: 1, created_ts: 0 }],
        copied_from: null,
      }),
      [`GET ${strategy}/versions/1`]: json({ version: 1, spec: toDocument(straddle()), schema_version: 1, created_ts: 0 }),
      [`GET ${strategy}/holdout`]: json({
        holdout_id: 'h1',
        from_date: '2026-10-01',
        to_date: '2026-10-28',
        locked_ts: 0,
        spent_ts: null,
        spent_run_id: null,
      }),
      ...PLANS,
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
    const panel = within(await screen.findByRole('group', { name: 'Hold-out' }))
    await panel.findByRole('option', { name: 'the late plan' })
    await userEvent.selectOptions(panel.getByLabelText('Brokerage plan'), '9')
    expect(
      await panel.findByText(
        'the late plan has no row in force for index options before 2026-10-22, so brokerage, GST and every net figure read unknown from 2026-10-01 to 2026-10-21. Choose a plan in force from 2026-10-01, or none (excl. brokerage).',
      ),
    ).toBeInTheDocument()
    await waitFor(() => expect(panel.getByRole('button', { name: 'Spend the hold-out' })).toBeEnabled())
  })
})
