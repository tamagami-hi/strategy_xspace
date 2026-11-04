import type { Route } from '../pages/admin/serve'
import { json } from '../pages/admin/serve'
import { signedIn } from '../support/routed'
import { DAY, DETAIL, TRADE, metrics } from './fixtures'

export const RUN = '/api/v1/runs/r1'
export const ME = 'GET /api/v1/auth/me'
export const NO_ADJUSTMENTS = json({ current_adjustment_id: null, items: [] })

export function tradesPage(view: string, net: number, trades = [TRADE]) {
  return json({ view, items: trades, next_cursor: null, total: trades.length, metrics: metrics(net, trades.length) })
}

export function viewRoutes(view: string, net: number, trades: number): Record<string, Route> {
  return {
    [`GET ${RUN}/metrics?adjustment=${view}`]: json({ view, metrics: metrics(net, trades) }),
    [`GET ${RUN}/daily?adjustment=${view}`]: json({ view, days: [{ ...DAY, net_pnl_paise: net }] }),
    [`GET ${RUN}/equity?adjustment=${view}`]: json({
      view,
      resolution: view === 'base' ? 'downsampled' : 'day',
      points: [{ ts: 1792381801000, date: '2026-10-19', equity_paise: net }],
    }),
    [`GET ${RUN}/trades?adjustment=${view}&limit=20`]: tradesPage(view, net),
    [`GET ${RUN}/trades?adjustment=${view}&limit=500`]: tradesPage(view, net),
  }
}

export function runRoutes(extra: Record<string, Route> = {}): Record<string, Route> {
  return {
    [ME]: signedIn(),
    [`GET ${RUN}`]: json(DETAIL),
    ...viewRoutes('base', -346903, 13),
    [`GET ${RUN}/fills?limit=500`]: json({ view: 'base', items: [], next_cursor: null, total: 0 }),
    [`GET ${RUN}/adjustments`]: NO_ADJUSTMENTS,
    ...extra,
  }
}
