import type { Metric, Metrics } from '../../src/api/types'
import type { Unknowns } from '../../src/api/types/unknowns'
import { json } from '../pages/admin/serve'
import { DAY, TRADE, metrics, positionOf } from './fixtures'
import { RUN } from './serveRun'

function none(n: number, unit = 'paise'): Metric {
  return { value: null, n, unit }
}

const PARTS = ['brokerage', 'gst']

export const LATE_METRICS = {
  ...metrics(0, 2, []),
  net_pnl: none(2),
  charges: none(8),
  win_rate: none(2, 'ratio'),
  avg_win: none(0),
  avg_loss: none(0),
  best_day: none(2),
  worst_day: none(2),
  max_drawdown: none(2),
  pnl_by_month: none(2),
  pnl_by_week: none(2),
  charges_by_component: { value: { brokerage: null, gst: null, stt: 975 }, n: 8, unit: 'paise' },
  calmar: none(2, 'number'),
} as unknown as Metrics

const SPAN = { fills: 4, trades: 2, days: 2, first_day: '2026-10-19', last_day: '2026-10-20' }

export const LATE_UNKNOWN: Unknowns = {
  causes: [
    {
      part: 'brokerage',
      ...SPAN,
      no_plan_row: [{ plan: 'Late', instrument_kind: 'index_option', from: '2026-10-22' }],
    },
    { part: 'gst', ...SPAN, follows: 'brokerage' },
  ],
  metrics: Object.fromEntries(
    ['net_pnl', 'charges', 'charges_by_component', 'win_rate', 'avg_win', 'avg_loss', 'best_day', 'worst_day', 'max_drawdown', 'pnl_by_month', 'pnl_by_week'].map((key) => [
      key,
      [0, 1],
    ]),
  ),
}

export const LATE_LINE =
  'Brokerage unknown on 4 fills over 2 days, 2026-10-19 to 2026-10-20: Late has no row in force for index options before 2026-10-22; GST unknown with brokerage'

export const EARLY_DAY = { ...DAY, charges_paise: null, net_pnl_paise: null, unknown: PARTS }
export const PRICED_DAY = { ...DAY, date: '2026-10-22', unknown: [] }
export const EARLY_TRADE = { ...TRADE, charges_nano_paise: null, net_pnl_nano_paise: null, unknown: PARTS }

const EARLY_OPEN = Date.parse('2026-10-19T09:15:00+05:30')
const DAYS_BETWEEN_MS = 3 * 86_400_000

const TRADES = json({
  view: 'base',
  items: [positionOf([EARLY_TRADE], { unknown: PARTS })],
  next_cursor: null,
  total: 1,
  trades_counted: 'positions',
  metrics: { trades: { value: 1, n: 1, unit: 'count' }, legs: 1, trades_counted: 'positions', win_rate: none(1, 'ratio'), avg_win: none(0), avg_loss: none(0) },
  unknown: { parts: PARTS, trades: 1 },
})

const BUCKET = {
  key: '1',
  trades: 1,
  win_rate: null,
  net_pnl_paise: null,
  avg_win_paise: null,
  avg_loss_paise: null,
  max_profit_paise: null,
  max_loss_paise: null,
  unknown: PARTS,
}

export function lateRoutes() {
  return {
    [`GET ${RUN}/metrics?adjustment=base`]: json({ view: 'base', metrics: LATE_METRICS, unknown: LATE_UNKNOWN }),
    [`GET ${RUN}/daily?adjustment=base`]: json({ view: 'base', days: [EARLY_DAY, PRICED_DAY] }),
    [`GET ${RUN}/equity?adjustment=base`]: json({
      view: 'base',
      resolution: 'downsampled',
      points: [
        { ts: EARLY_OPEN, date: EARLY_DAY.date, equity_paise: null },
        { ts: EARLY_OPEN + DAYS_BETWEEN_MS, date: PRICED_DAY.date, equity_paise: null },
      ],
    }),
    [`GET ${RUN}/positions?adjustment=base&limit=500`]: TRADES,
    [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({ by: 'dte', trades_counted: 'positions', rows: [BUCKET] }),
  }
}
