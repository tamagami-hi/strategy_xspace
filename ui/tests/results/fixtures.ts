import type { DayRow, LotSizeRowUsed, Metric, Metrics, RunDetail, TradeRow } from '../../src/api/types'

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

export const DAY: DayRow = {
  date: '2026-10-19',
  status: 'traded',
  trades: 2,
  gross_pnl_paise: 200000,
  spread_slippage_paise: 4000,
  charges_paise: 26514,
  net_pnl_paise: 173486,
  max_open_profit_paise: 250000,
  max_open_loss_paise: -90000,
  max_profit_ts: 1792390000000,
  max_loss_ts: 1792385000000,
  dte_nearest: 1,
  weekday: 'mon',
  first_entry_ts: 1792381801000,
  vix_open_x100: 1412,
  vix_entry_x100: 1398,
  regime_labels: {},
  gaps: 0,
  kept: true,
  removed_by: null,
}

export const TRADE: TradeRow = {
  trade_id: 1,
  leg: 0,
  security_id: 72,
  underlying: 'NIFTY',
  option_type: 'CE',
  strike_paise: 2500000,
  expiry: '2026-10-20',
  dte: 1,
  entry_ts: 1792381801000,
  exit_ts: 1792403101000,
  entry_date: '2026-10-19',
  weekday: 'mon',
  side: 'sell',
  quantity: 65,
  entry_price_paise: 10170,
  exit_price_paise: 8030,
  gross_pnl_paise: 139100,
  spread_slippage_paise: 1300,
  charges_nano_paise: '1499434927656',
  net_pnl_nano_paise: '131685565072344',
  mae_paise: -42000,
  mfe_paise: 151000,
  holding_seconds: 21300,
  exit_reason: 'time_exit',
  pct_slippage_nano_paise: null,
}

export const DETAIL: RunDetail = {
  id: 'r1',
  name: 'straddle Oct',
  strategy: { id: 's1', name: 'straddle', version: 1 },
  date_from: '2026-10-19',
  date_to: '2026-10-28',
  capital_paise: null,
  benchmark_sharpe: null,
  base_view: {
    filters: { dte: null, weekdays: null, vix: null, excluded_dates: null },
    slippage: { pct_of_premium: null },
  },
  status: 'done',
  current_adjustment_id: null,
  days_done: 7,
  days_total: 7,
  owner: { username: 'ann' },
  shared_by: null,
  error: null,
  analyses: [],
  job: null,
}

export const INSTRUMENT_72 = {
  security_id: 72,
  key: 'OPT:NFO:NIFTY:2026-10-20:2500000:CE',
  kind: 'OPT',
  underlying: 'NIFTY',
  expiry: '2026-10-20',
  strike_paise: 2500000,
  option_type: 'CE',
  first_date: '2026-10-19',
  last_date: '2026-10-20',
}
