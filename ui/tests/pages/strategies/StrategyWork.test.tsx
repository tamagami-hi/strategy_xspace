import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../../src/builder/draft'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt, signedIn } from '../../support/routed'
import { json } from '../admin/serve'

const STRATEGY = '/api/v1/strategies/s1'
const DETAIL = {
  id: 's1',
  name: 'the straddle',
  description: null,
  latest_version: 1,
  archived: false,
  created_ts: 0,
  updated_ts: 0,
  versions: [{ version: 1, created_ts: 0 }],
  copied_from: null,
}
const OF_IT = { id: 's1', name: 'the straddle', version: 1 }
const RUN = {
  id: 'r1',
  name: 'the straddle, October',
  strategy: OF_IT,
  date_from: '2026-10-01',
  date_to: '2026-10-28',
  status: 'done',
  days_done: 20,
  days_total: 20,
  metrics: null,
}
const SWEEP = {
  id: 'w1',
  kind: 'walk_forward',
  search: 'grid',
  status: 'running',
  objective: 'net_pnl',
  strategy: OF_IT,
  parameters: {},
  trials_total: 8,
  trials_done: 3,
  lifetime_trials: 8,
  best_trial: null,
  analysis_id: null,
}
const page = (items: unknown[]) => json({ items, next_cursor: null, total: items.length })
const ROUTES = {
  'GET /api/v1/auth/me': signedIn('user'),
  'GET /api/v1/market/underlyings': json(CATALOGUE),
  [`GET ${STRATEGY}`]: json(DETAIL),
  [`GET ${STRATEGY}/versions/1`]: json({ version: 1, spec: toDocument(straddle()), schema_version: 1, created_ts: 0 }),
}

async function runsTab(routes: Record<string, ReturnType<typeof json>>) {
  const rendered = renderAt('/strategies/s1', { ...ROUTES, ...routes })
  await userEvent.click(await screen.findByRole('tab', { name: 'Runs' }))
  return rendered
}

describe("a strategy's runs and sweeps", () => {
  it('lists the runs and the sweeps of this strategy alone, each opening its result', async () => {
    const { sent } = await runsTab({
      'GET /api/v1/runs?strategy_id=s1&limit=500': page([RUN]),
      'GET /api/v1/sweeps?strategy_id=s1&limit=500': page([SWEEP]),
    })
    const runs = within(await screen.findByRole('table', { name: 'Runs of this strategy' }))
    expect(runs.getByRole('link', { name: 'the straddle, October' })).toHaveAttribute('href', '/runs/r1')
    expect(runs.getByText('2026-10-01 to 2026-10-28')).toBeInTheDocument()
    expect(runs.getByText('20 of 20')).toBeInTheDocument()
    const sweeps = within(await screen.findByRole('table', { name: 'Sweeps of this strategy' }))
    expect(sweeps.getByRole('link', { name: 'Walk-forward, version 1' })).toHaveAttribute('href', '/sweeps/w1')
    expect(sweeps.getByText('3 of 8')).toBeInTheDocument()
    expect(sent.map((each) => each.path)).toContain('/api/v1/runs?strategy_id=s1&limit=500')
  })

  it('says when there are none, and what could not be read', async () => {
    await runsTab({
      'GET /api/v1/runs?strategy_id=s1&limit=500': page([]),
      'GET /api/v1/sweeps?strategy_id=s1&limit=500': json({ error: { code: 'internal', message: 'the database is away' } }, 500),
    })
    expect(await screen.findByText('No run of this strategy yet')).toBeInTheDocument()
    expect(await screen.findByRole('alert')).toHaveTextContent('The sweeps of this strategy could not be read: the database is away')
  })
})
