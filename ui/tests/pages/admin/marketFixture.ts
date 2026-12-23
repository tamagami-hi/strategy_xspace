export const MARKET = 'GET /api/v1/admin/market'
const GIB = 1024 ** 3
export const AT = 1_793_449_800_000
export const overview = {
  scan: {
    source_days: {
      archive_chain: { accepted: 388, refused: 2, left_out: 0 },
      archive_matrix: { accepted: 126, refused: 0, left_out: 0 },
      candle: { accepted: 1200, refused: 3, left_out: 41 },
    },
    last_scan: { status: 'done', finished_ts: AT, error: null },
  },
  archive: {
    sources: [
      {
        source: 'INDICES/NIFTY',
        days: 390,
        accepted: 388,
        refused: 2,
        left_out: 0,
        frames: 8_772_310,
        refused_frames: 14,
        duplicates: 0,
        axis_untrusted_days: 144,
        schema_version: 1,
        first_date: '2025-04-01',
        last_date: '2026-10-30',
      },
      {
        source: 'STOCKS',
        days: 69,
        accepted: 60,
        refused: 0,
        left_out: 0,
        frames: null,
        refused_frames: null,
        duplicates: null,
        axis_untrusted_days: 0,
        schema_version: null,
        first_date: '2026-07-01',
        last_date: '2026-10-30',
      },
    ],
  },
  store: {
    configured: true,
    budget_gib: 800,
    used_bytes: 12 * GIB,
    stored_days: 3,
    days: [],
  },
  candles: { configured: false, available: false },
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
