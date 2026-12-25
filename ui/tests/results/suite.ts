import { json } from '../pages/admin/serve'
import { DETAIL } from './fixtures'
import { RUN } from './serveRun'

export const ANALYSIS = '/api/v1/analyses/an1'
const FIGURE = { data: [{ type: 'bar', x: [1] }], layout: {} }

export function item(value: number | null, extra: object = {}) {
  return { value, n: 141, ci: null, method: 'a method', seed: null, unit: 'paise', ...extra }
}

export function suiteRoutes({
  figures = [],
  tables = {},
  items = {},
  detail = {},
  status = 'done',
}: {
  figures?: string[]
  tables?: Record<string, object[]>
  items?: Record<string, object>
  detail?: object
  status?: string
}) {
  const suite = { analysis_id: 'an1', adjustment_id: null, kind: 'full', status }
  return {
    [`GET ${RUN}`]: json({ ...DETAIL, analyses: [suite], ...detail }),
    [`GET ${ANALYSIS}`]: json({
      id: 'an1',
      status,
      kind: 'full',
      subject_kind: 'run',
      subject_ids: ['r1'],
      adjustment_id: null,
      parameters: {},
      seed: '1',
      starts_after_ts: null,
      summary: { status: 'complete' },
      figures,
      tables: Object.keys(tables),
    }),
    [`GET ${ANALYSIS}/report`]: json({ status: 'complete', items, failed: [], missing: {} }),
    ...Object.fromEntries(figures.map((name) => [`GET ${ANALYSIS}/figures/${name}`, json(FIGURE)])),
    ...Object.fromEntries(Object.entries(tables).map(([name, rows]) => [`GET ${ANALYSIS}/tables/${name}`, json({ name, rows })])),
  }
}
