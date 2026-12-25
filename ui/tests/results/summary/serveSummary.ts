import { screen, within } from '@testing-library/react'
import { appQueryClient } from '../../../src/api/queryClient'
import { json } from '../../pages/admin/serve'
import { renderAt } from '../../support/routed'
import { DAY, DETAIL, TRADE } from '../fixtures'
import { RUN, runRoutes } from '../serveRun'
import { CAPITAL, RANGE, keyed, straddle } from './made'

const MONTHS = { '2026-01': -320_000, '2026-02': 910_500, '2026-03': null }
const WEEKS = { '2026-W02': -725_183, '2026-W03': 410_000 }
const NANO = 1_000_000_000
const START = Date.parse('2026-01-05T09:20:00+05:30')
const DAY_MS = 86_400_000

export function row(key: string, trades: number, net: number, won: number) {
  return { key, trades, legs: trades * 4, gross_pnl_paise: net, net_pnl_paise: net, win_rate: won, wins: trades }
}

function position(id: number, date: string, net: number, dte: number) {
  return {
    position: id,
    underlying: 'NIFTY',
    entry_ts: 1_792_381_801_000,
    exit_ts: 1_792_403_101_000,
    entry_date: date,
    weekday: 'tue',
    dte,
    vix_entry_x100: 1400,
    exit_reasons: ['time_exit'],
    holding_seconds: 21_300,
    gross_pnl_paise: net,
    spread_slippage_paise: 0,
    charges_nano_paise: '0',
    pct_slippage_nano_paise: null,
    net_pnl_nano_paise: String(BigInt(net) * BigInt(NANO)),
    legs: [{ ...TRADE, trade_id: id, position: id }],
  }
}

export function page(items: object[], extra: object = {}) {
  return json({ view: 'base', items, next_cursor: null, total: 56, metrics: straddle(), ...extra })
}

export const FIRST = position(31, '2026-07-14', 3_282_228, 0)
export const SECOND = position(12, '2026-03-10', 911_000, 0)
export const LOST = position(1, '2026-01-05', -725_183, 1)
export const UNPRICED = { ...position(3, '2026-01-12', 0, 1), net_pnl_nano_paise: null }
export const EVERY = `GET ${RUN}/positions?adjustment=base&limit=500`
export const BEST_TWO = `GET ${RUN}/positions?adjustment=base&sort=net_pnl&order=desc&limit=2`
export const WORST_ONE = `GET ${RUN}/positions?adjustment=base&sort=net_pnl&order=asc&limit=1`
export const POINTS = Array.from({ length: 6 }, (_, at) => ({
  ts: START + at * DAY_MS,
  date: new Date(START + at * DAY_MS).toISOString().slice(0, 10),
  equity_paise: at * 100,
}))

function routes(extra = {}, made: Record<string, unknown> = {}) {
  return runRoutes({
    [`GET ${RUN}`]: json({ ...DETAIL, capital_paise: CAPITAL, date_from: RANGE.from, date_to: RANGE.to }),
    [`GET ${RUN}/metrics?adjustment=base`]: json({
      view: 'base',
      metrics: straddle({
        pnl_by_month: keyed(MONTHS),
        pnl_by_week: keyed(WEEKS),
        max_drawdown: { value: 1_231_711, n: 141, unit: 'paise', episode: { start: '2026-01-06', trough: '2026-01-07', recovery: '2026-01-08' } },
        ...made,
      }),
    }),
    [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days: [RANGE.from, RANGE.to].map((date) => ({ ...DAY, date })) }),
    [`GET ${RUN}/equity?adjustment=base`]: json({ view: 'base', resolution: 'downsampled', points: POINTS }),
    [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({
      by: 'dte',
      trades_counted: 'positions',
      dte_basis: 'calendar',
      rows: [row('0', 28, 3_920_000, 0.75), row('1', 28, 1_533_213, 17 / 28)],
    }),
    [EVERY]: page([LOST, position(2, '2026-01-06', 120_000, 0), UNPRICED, SECOND, FIRST]),
    [BEST_TWO]: page([FIRST, SECOND]),
    [WORST_ONE]: page([LOST]),
    ...extra,
  })
}

export async function opened(extra = {}, made = {}) {
  const rendered = renderAt('/runs/r1', routes(extra, made), appQueryClient())
  return { ...rendered, panel: within(await screen.findByRole('tabpanel', { name: 'Summary' })) }
}

export function readsOf(sent: { method: string; path: string }[], part: string) {
  return sent.filter(({ path }) => path.includes(part)).map(({ method, path }) => `${method} ${path}`)
}

export function texts(table: HTMLElement) {
  return within(table)
    .getAllByRole('row')
    .map((each) => [...each.children].map((cell) => cell.textContent))
}
