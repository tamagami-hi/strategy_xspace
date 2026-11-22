import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { runRoutes } from './serveRun'

export const ANALYSIS = '/api/v1/analyses/an1'
export const FIGURE = { data: [{ type: 'histogram', x: [1] }], layout: { title: { text: 'Null' } } }
export const CLOSE = Date.parse('2026-10-19T15:40:00+05:30')
export const REPORT = {
  status: 'complete',
  items: {
    'permutation.p_value': {
      value: 0.0312,
      n: 61,
      ci: null,
      method: 'sign-flip permutation test',
      seed: '123',
      unit: 'p-value',
    },
    'permutation.mean_daily_net_pnl': {
      value: 123456,
      n: 61,
      ci: [100000, 150000],
      method: 'mean of the daily net P&L',
      seed: null,
      unit: 'paise per day',
    },
  },
  failed: [],
  missing: {},
}
export const DONE = {
  id: 'an1',
  status: 'done',
  kind: 'full',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: null,
  parameters: {},
  seed: '123',
  starts_after_ts: null,
  summary: { status: 'complete' },
  figures: ['permutation'],
  tables: ['permutation'],
}
export const LISTED = { analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' }
export const RUN_WITH = (analyses: unknown[]) => json({ ...DETAIL, analyses })

export async function openAnalysis(extra = {}) {
  const shown = renderAt('/runs/r1', runRoutes(extra))
  await userEvent.click(await screen.findByRole('tab', { name: 'Statistics' }))
  return { ...shown, region: await screen.findByRole('region', { name: 'Statistics' }) }
}
