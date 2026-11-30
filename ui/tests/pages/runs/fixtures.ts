import type { JobRow, JobTarget } from '../../../src/api/types/runs'
import { metrics } from '../../results/fixtures'

export const JOBS_PATH = 'GET /api/v1/jobs?limit=100'
export const ACTIVE_JOBS_PATH = 'GET /api/v1/jobs?status=queued,claimed,running&order=newest&limit=100'
export const FINISHED_JOBS_PATH = 'GET /api/v1/jobs?status=done,failed,cancelled&order=finished&limit=4'
export const RUNS_PATH = 'GET /api/v1/runs?limit=500'
export const SHARED_PATH = 'GET /api/v1/shared?limit=500'
export const STRATEGIES_PATH = 'GET /api/v1/strategies?limit=500'
export const CLOSE_1540 = Date.UTC(2026, 9, 30, 10, 10)
export const CREATED_0915 = Date.UTC(2026, 9, 30, 3, 45)

export function page<T>(items: T[], next: string | null = null) {
  return { items, next_cursor: next, total: items.length }
}

export function jobsRead(sent: { method: string; path: string }[]) {
  return sent.filter((each) => each.method === 'GET' && each.path.startsWith('/api/v1/jobs?')).map((each) => each.path)
}

export function job(id: string, patch: Partial<JobRow> & { target?: JobTarget & { dates?: string[] } }): JobRow {
  return {
    job_id: id,
    kind: 'builder_run',
    target: { run_id: `run-${id}` },
    status: 'queued',
    progress: null,
    reason: null,
    starts_after_ts: null,
    error: null,
    created_ts: CREATED_0915,
    started_ts: null,
    finished_ts: null,
    ...patch,
  }
}

export function run(id: string, patch: Record<string, unknown> = {}) {
  return {
    id,
    name: `run ${id}`,
    strategy: { id: 's1', name: 'straddle', version: 2 },
    date_from: '2026-10-19',
    date_to: '2026-10-28',
    status: 'done',
    days_done: 7,
    days_total: 7,
    metrics: metrics(34900, 13),
    ...patch,
  }
}

export function shared(id: string, patch: Record<string, unknown> = {}) {
  return {
    run_id: id,
    name: `shared ${id}`,
    owner: { username: 'bea' },
    strategy_name: 'iron fly',
    shared_ts: CLOSE_1540,
    metrics: metrics(-5000, 4),
    ...patch,
  }
}
