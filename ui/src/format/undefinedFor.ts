export const UNDEFINED = 'undefined'

const NO_DAY = 'no day in the view'
const NO_TRADE = 'no trade in the view'
const NO_LOT = 'no lot traded in the view'
const NO_FILL = 'no fill in the view'
const NO_DRAWDOWN = 'no drawdown to divide by'
const TWO_DAYS = 'fewer than two days, or every day the same'
const FEW_DAYS = 'fewer than two days'
const NO_WIN = 'no winning trade'
const NO_LOSS = 'no losing trade'
const NOT_ALIKE = 'fewer than three sessions, or one of the two never moved, or a trade on another index'

const DAYS = {
  net_pnl: NO_DAY,
  gross_pnl: NO_DAY,
  best_day: NO_DAY,
  worst_day: NO_DAY,
  avg_day: NO_DAY,
  expectancy_day: NO_DAY,
  win_days_share: 'no day traded in the view',
  pi: NO_DAY,
  pnl_by_week: NO_DAY,
  pnl_by_month: NO_DAY,
  max_drawdown: NO_DAY,
  time_under_water: NO_DAY,
  drawdowns_top5: NO_DAY,
  intraday_max_drawdown: 'no second of the view has an equity',
  intraday_worst: NO_DAY,
  streak_win_days: NO_DAY,
  streak_loss_days: NO_DAY,
  var_95: FEW_DAYS,
  var_99: FEW_DAYS,
  es_95: FEW_DAYS,
  es_99: FEW_DAYS,
  cf_var_95: 'fewer than four days, or every day the same',
  tail_ratio: 'fewer than two days, or its lower tail is zero',
  skew: 'fewer than three days, or every day the same',
  excess_kurtosis: 'fewer than four days, or every day the same',
  jarque_bera_p: 'fewer than four days, or every day the same',
  t_stat_nw: TWO_DAYS,
}

const RATIOS = {
  sharpe: TWO_DAYS,
  sharpe_lo: TWO_DAYS,
  sharpe_se_lo: TWO_DAYS,
  sharpe_se_mo: TWO_DAYS,
  psr_0: TWO_DAYS,
  psr_benchmark: TWO_DAYS,
  min_trl: 'the Sharpe is not above zero, so no record is long enough',
  sortino: 'fewer than two days, or none below the risk-free rate',
  calmar: NO_DRAWDOWN,
  recovery_factor: NO_DRAWDOWN,
  ulcer_index: NO_DAY,
  ulcer_performance: NO_DRAWDOWN,
  omega_0: 'no losing day to divide by',
  gain_to_pain: 'no losing month to divide by',
  corr_index_oc: NOT_ALIKE,
  corr_vix_change: NOT_ALIKE,
  beta_index: NOT_ALIKE,
}

const TRADES = {
  win_rate: NO_TRADE,
  win_rate_ci: NO_TRADE,
  avg_win: NO_WIN,
  largest_win_trade: NO_WIN,
  avg_loss: NO_LOSS,
  largest_loss_trade: NO_LOSS,
  payoff_ratio: 'no winning or no losing trade',
  profit_factor: 'no losing trade to divide by',
  expectancy_trade: NO_TRADE,
  sqn: 'fewer than two trades, or every trade the same',
  runs_test_p: 'no winning or no losing trade, or too few to test',
  streak_win_trades: NO_TRADE,
  streak_loss_trades: NO_TRADE,
  mc_max_drawdown_p50: NO_TRADE,
  mc_max_drawdown_p95: NO_TRADE,
  mc_loss_streak_p95: NO_TRADE,
  edge_ratio: 'no trade ever stood against its entry',
  avg_holding_seconds: NO_TRADE,
  net_pnl_per_lot: NO_LOT,
  charges: NO_FILL,
  cost_per_trade: NO_TRADE,
  cost_share_of_gross: 'the gross P&L is not above zero',
  slippage_measured: NO_FILL,
}

export const UNDEFINED_FOR: Record<string, string> = { ...DAYS, ...RATIOS, ...TRADES }
