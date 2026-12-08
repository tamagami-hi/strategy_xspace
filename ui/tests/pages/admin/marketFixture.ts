export const MARKET = 'GET /api/v1/admin/market'
const GIB = 1024 ** 3
export const AT = 1_793_449_800_000
export const overview = {
  registry: {
    ids: 12614,
    last_check: { status: 'done', finished_ts: AT, error: null },
    last_rebuild: { reproduced: true, source_days: 516, keys: 12614, difference: null, finished_ts: AT },
    withdrawn: [],
    withdrawn_problem: null,
  },
  archive: {
    sources: [
      { source: 'INDICES/NIFTY', days: 390, registered: 390, first_date: '2025-04-01', last_date: '2026-10-30' },
      { source: 'STOCKS', days: 69, registered: 60, first_date: '2026-07-01', last_date: '2026-10-30' },
    ],
  },
  store: {
    configured: true,
    budget_gib: 800,
    used_bytes: 12 * GIB,
    stored_days: 3,
    days: [],
  },
  candles: { available: false },
  risk_free_rate: { effective_from: '2026-10-01', rate_ppb: 52_500_000, entered_ts: AT, age_days: 9, source: 'admin', verified: false },
  rate_import: { configured: true, last: null, folder_changed: false, open: 0 },
  lot_refresh: {
    configured: true,
    last: {
      status: 'done',
      finished_ts: AT,
      error: null,
      summary: { file_date: '2026-10-30', added: 2, corrected: 1, unchanged: 330 },
    },
  },
}
