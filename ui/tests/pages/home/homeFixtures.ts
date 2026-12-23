import type { Catalogue, MarketStatus } from '../../../src/api/types'
import type { MarketOverview, UsageRow } from '../../../src/api/types/admin'
import { json } from '../admin/serve'
import { ACTIVE_JOBS_PATH, FINISHED_JOBS_PATH, RUNS_PATH, SHARED_PATH, STRATEGIES_PATH, page } from '../runs/fixtures'
import { CLOSED, renderAt, signedIn } from '../../support/routed'

export const SWEEPS_PATH = 'GET /api/v1/sweeps?limit=500'
export const ANALYSES_PATH = 'GET /api/v1/analyses?limit=500'
export const CATALOGUE_PATH = 'GET /api/v1/market/underlyings'
export const ADMIN_MARKET_PATH = 'GET /api/v1/admin/market'
export const USAGE_PATH = 'GET /api/v1/admin/usage'
export const HEALTH_PATH = 'GET /health'
export const STATUS_PATH = 'GET /api/v1/market/status'
export const ME_PATH = 'GET /api/v1/auth/me'

function underlying(name: string, lastDate: string, backtestable: boolean) {
  return {
    name,
    kind: 'index' as const,
    exchange: 'NSE',
    instruments: [
      { instrument: 'spot' as const, source: `index:${name}`, first_date: '2026-07-23', last_date: lastDate, days: 84 },
    ],
    untrusted_days: [],
    unscanned_days: [],
    backtestable,
    reasons: [],
  }
}

export const CATALOGUE: Catalogue = {
  as_of_ts: 0,
  range: null,
  include_untrusted_days: false,
  underlyings: [underlying('NIFTY', '2026-11-20', true), underlying('SENSEX', '2026-11-19', false)],
}

export const OPEN: MarketStatus = {
  ...CLOSED,
  trading_day: true,
  session_open: true,
  opens_ts: Date.UTC(2026, 10, 23, 3, 45),
  closes_ts: Date.UTC(2026, 10, 23, 10, 0),
  hold_on: false,
  work_held: false,
}

export function overview(patch: Partial<MarketOverview> = {}): MarketOverview {
  return {
    scan: {
      source_days: {
        archive_chain: { accepted: 390, refused: 2, left_out: 0 },
        archive_matrix: { accepted: 126, refused: 0, left_out: 0 },
        candle: { accepted: 1200, refused: 0, left_out: 4 },
      },
      last_scan: { status: 'done', finished_ts: 0, error: null },
    },
    archive: { sources: [] },
    store: { configured: true, budget_gib: 20, used_bytes: 5 * 1024 ** 3, stored_days: 84, days: [] },
    candles: { configured: false, available: false },
    risk_free_rate: null,
    rate_import: { configured: true, last: null, folder_changed: false, open: 0 },
    lot_refresh: { configured: true, last: null },
    ...patch,
  }
}

export function usage(username: string, bytes: number, patch: Partial<UsageRow> = {}): UsageRow {
  return {
    user: { id: username, username },
    storage_bytes: bytes,
    storage_known: true,
    runs: 1,
    sweeps: 0,
    analyses: 1,
    running_jobs: 0,
    last_login_ts: null,
    ...patch,
  }
}

export const HOME_ROUTES = {
  [ACTIVE_JOBS_PATH]: json(page([])),
  [FINISHED_JOBS_PATH]: json(page([])),
  [RUNS_PATH]: json(page([])),
  [SWEEPS_PATH]: json(page([])),
  [ANALYSES_PATH]: json(page([])),
  [SHARED_PATH]: json(page([])),
  [STRATEGIES_PATH]: json(page([])),
  [CATALOGUE_PATH]: json(CATALOGUE),
  [ADMIN_MARKET_PATH]: json(overview()),
  [USAGE_PATH]: json({ items: [usage('admin', 1024)] }),
}

export type Routes = Parameters<typeof renderAt>[1]

export function renderHome(routes: Routes = {}) {
  return renderAt('/', { ...HOME_ROUTES, ...routes })
}

export function renderPlainHome(routes: Routes = {}) {
  return renderHome({ [ME_PATH]: signedIn('user'), ...routes })
}
