import type { LotSizeRowUsed, Metric, Metrics } from '../../src/api/types'

export const LOT: LotSizeRowUsed = {
  id: 3,
  underlying: 'NIFTY',
  instrument_kind: 'index_option',
  lot_size: 65,
  first_expiry: '2026-01-06',
  verified: false,
}

function paise(value: number | null, n: number, extra: Partial<Metric> = {}): Metric {
  return { value, n, unit: 'paise', ...extra }
}

export function metrics(net: number, trades: number, labels: string[] = ['excl. brokerage']): Metrics {
  return {
    gross_pnl: paise(-195000, 7),
    slippage_measured: paise(52520, 26),
    slippage_pct: paise(122976, 26),
    charges: paise(28927, 26),
    net_pnl: paise(net, 7),
    trades: { value: trades, n: trades, unit: 'count' },
    days_total: { value: 7, n: 7, unit: 'count' },
    days_traded: { value: 6, n: 7, unit: 'count' },
    pi: { value: 6 / 7, n: 7, unit: 'ratio' },
    win_rate: { value: 9 / 13, n: 13, unit: 'ratio' },
    avg_win: paise(84225.50125, 9),
    avg_loss: paise(-276231.46, 4),
    best_day: paise(173486, 7, { date: '2026-10-19' }),
    worst_day: paise(-761896, 7, { date: '2026-10-28' }),
    max_drawdown: paise(1040847, 7, { episode: { start: '2026-10-23', trough: '2026-10-28', recovery: null } }),
    max_drawdown_trading_days: { value: 2, n: 7, unit: 'count', censored: true },
    max_drawdown_calendar_days: { value: 5, n: 7, unit: 'count', censored: true },
    labels,
  }
}
