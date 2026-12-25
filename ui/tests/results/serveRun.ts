import type { Route } from '../pages/admin/serve'
import { json } from '../pages/admin/serve'
import { signedIn } from '../support/routed'
import type { PositionRow } from '../../src/api/types/positions'
import { DAY, DETAIL, POSITION, SLIPPAGE, TRADE, metrics } from './fixtures'

export const RUN = '/api/v1/runs/r1'
export const ME = 'GET /api/v1/auth/me'
export const VERSION = 'GET /api/v1/strategies/s1/versions/1'
export const NO_ADJUSTMENTS = json({ current_adjustment_id: null, items: [] })

export function version(type: string) {
  return {
    version: 1,
    spec: {
      underlying: { type: 'index', name: 'NIFTY' },
      strategy_type: { type },
      filters: DETAIL.base_view.filters,
      slippage: DETAIL.base_view.slippage,
    },
  }
}

export function tradesPage(view: string, net: number, trades = [TRADE]) {
  return json({ view, items: trades, next_cursor: null, total: trades.length, metrics: metrics(net, trades.length) })
}

export function positionsPage(view: string, net: number, positions: PositionRow[] = [POSITION]) {
  return json({
    view,
    trades_counted: 'positions',
    items: positions,
    next_cursor: null,
    total: positions.length,
    metrics: metrics(net, positions.length),
  })
}

export const BEST = 'sort=net_pnl&order=desc&limit=2'
export const WORST = 'sort=net_pnl&order=asc&limit=1'

function wholeTradeRoutes(view: string, net: number): Record<string, Route> {
  const positions = `GET ${RUN}/positions?adjustment=${view}`
  const reply = positionsPage(view, net)
  const by = (key: string) => `GET ${RUN}/breakdown?adjustment=${view}&by=${key}&count=positions`
  const rows = json({ by: 'dte', trades_counted: 'positions', rows: [] })
  return {
    [`${positions}&${BEST}`]: reply,
    [`${positions}&${WORST}`]: reply,
    [`${positions}&limit=500`]: reply,
    ...Object.fromEntries(['dte', 'weekday', 'month', 'hour', 'exit_reason', 'vix_band'].map((key) => [by(key), rows])),
  }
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
    [`GET ${RUN}/slippage?adjustment=${view}`]: json({ view, slippage: SLIPPAGE }),
    ...wholeTradeRoutes(view, net),
  }
}

export function runRoutes(extra: Record<string, Route> = {}): Record<string, Route> {
  return {
    [ME]: signedIn(),
    [`GET ${RUN}`]: json(DETAIL),
    ...viewRoutes('base', -346903, 13),
    [`GET ${RUN}/fills?limit=500`]: json({ view: 'base', items: [], next_cursor: null, total: 0 }),
    [`GET ${RUN}/adjustments`]: NO_ADJUSTMENTS,
    [`GET ${RUN}/shares`]: json({ items: [] }),
    [VERSION]: json(version('intraday')),
    ...extra,
  }
}
