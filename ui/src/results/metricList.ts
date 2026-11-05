export const NEEDS_CAPITAL = new Set([
  'sharpe',
  'sharpe_lo',
  'sortino',
  'omega_0',
  'gain_to_pain',
  'recovery_factor',
  'ulcer_index',
  'ulcer_performance',
])

export const PSR_BENCHMARK = 'psr_benchmark'

export type MetricLine = readonly [key: string, label: string, basis: string]

export const METRIC_GROUPS: readonly (readonly [string, readonly MetricLine[]])[] = [
  [
    'P&L',
    [
      ['net_pnl_per_lot', 'Net P&L per lot', 'lots'],
      ['charges_by_component', 'Charges by component', 'fills'],
      ['pnl_by_week', 'P&L by week', 'days'],
      ['pnl_by_month', 'P&L by month', 'days'],
    ],
  ],
  [
    'The trades',
    [
      ['pi', 'Share of days traded, π', 'days'],
      ['expectancy_day', 'Expectancy per day', 'days'],
      ['sqn', 'System Quality Number', 'trades'],
    ],
  ],
  [
    'The days',
    [
      ['avg_day', 'Average day', 'days'],
      ['win_days_share', 'Share of winning days', 'days traded'],
      ['intraday_worst', 'Intraday worst', 'seconds'],
    ],
  ],
  [
    'Drawdowns',
    [
      ['time_under_water', 'Time under water', 'days'],
      ['drawdowns_top5', 'Five deepest drawdowns', 'days'],
      ['intraday_max_drawdown', 'Intraday maximum drawdown', 'seconds'],
    ],
  ],
  [
    'Ratios',
    [
      ['sharpe_lo', 'Sharpe, Lo corrected', 'days'],
      ['omega_0', 'Omega at zero', 'days'],
      ['gain_to_pain', 'Gain to pain', 'days'],
      ['recovery_factor', 'Recovery factor', 'days'],
      ['ulcer_index', 'Ulcer index', 'days'],
      ['ulcer_performance', 'Ulcer performance index', 'days'],
    ],
  ],
  [
    'Inference',
    [
      ['t_stat_nw', 't-statistic, Newey–West', 'days'],
      ['sharpe_se_lo', 'Sharpe standard error, Lo', 'days'],
      ['sharpe_se_mo', 'Sharpe standard error, Mertens–Opdyke', 'days'],
      ['psr_0', 'Probabilistic Sharpe against zero', 'days'],
      [PSR_BENCHMARK, 'Probabilistic Sharpe against your benchmark', 'days'],
      ['min_trl', 'Minimum track record length', 'days'],
      ['win_rate_ci', 'Win rate interval', 'trades'],
      ['mc_max_drawdown_p50', 'Monte Carlo drawdown, median', 'trades'],
      ['mc_max_drawdown_p95', 'Monte Carlo drawdown, 95th percentile', 'trades'],
      ['mc_loss_streak_p95', 'Monte Carlo loss streak, 95th percentile', 'trades'],
    ],
  ],
  [
    'Tail',
    [
      ['var_95', 'Value at risk, 95%', 'days'],
      ['var_99', 'Value at risk, 99%', 'days'],
      ['es_95', 'Expected shortfall, 95%', 'days'],
      ['es_99', 'Expected shortfall, 99%', 'days'],
      ['cf_var_95', 'Cornish–Fisher value at risk, 95%', 'days'],
      ['tail_ratio', 'Tail ratio', 'days'],
      ['skew', 'Skew', 'days'],
      ['excess_kurtosis', 'Excess kurtosis', 'days'],
      ['jarque_bera_p', 'Jarque–Bera p-value', 'days'],
    ],
  ],
  [
    'Streaks',
    [
      ['streak_win_days', 'Longest run of winning days', 'days'],
      ['streak_loss_days', 'Longest run of losing days', 'days'],
      ['runs_test_p', 'Runs test p-value', 'days'],
    ],
  ],
  [
    'Trade quality',
    [
      ['edge_ratio', 'Edge ratio', 'trades'],
      ['avg_holding_seconds', 'Average holding, seconds', 'trades'],
    ],
  ],
  [
    'Costs',
    [
      ['cost_share_of_gross', 'Costs as a share of gross', 'fills'],
      ['cost_per_trade', 'Cost per trade', 'trades'],
    ],
  ],
  [
    'Benchmark',
    [
      ['corr_index_oc', "Correlation with NIFTY's open to close", 'days'],
      ['corr_vix_change', "Correlation with India VIX's change", 'days'],
      ['beta_index', 'Beta to the index', 'days'],
    ],
  ],
]
