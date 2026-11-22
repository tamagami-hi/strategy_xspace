import { PSR_BENCHMARK } from './metricList'
import type { TileLine } from './tileViews'

export const HEADLINE: readonly TileLine[] = [
  ['net_pnl', 'Net P&L', 'days'],
  ['win_rate', 'Win rate', 'trades'],
  ['profit_factor', 'Profit factor', 'trades'],
  ['max_drawdown', 'Maximum drawdown', 'days'],
  ['sharpe', 'Sharpe', 'days'],
  ['trades', 'Trades', 'trades'],
  ['expectancy_trade', 'Expectancy', 'trades'],
  ['charges', 'Charges', 'fills'],
]

export interface Section {
  title: string
  about: string
  lines: readonly TileLine[]
}

export const PERFORMANCE: readonly Section[] = [
  {
    title: 'Returns',
    about: 'What the view made, over the days it kept.',
    lines: [
      ['net_pnl', 'Net P&L', 'days'],
      ['gross_pnl', 'Gross P&L', 'days'],
      ['net_pnl_per_lot', 'Net P&L per lot', 'lots'],
      ['best_day', 'Best day', 'days'],
      ['worst_day', 'Worst day', 'days'],
      ['avg_day', 'Average day', 'days'],
      ['win_days_share', 'Share of winning days', 'days traded'],
      ['days_traded', 'Days traded', 'days'],
      ['days_kept', 'Days kept', 'days'],
      ['pi', 'Share of days traded, π', 'days'],
      ['pnl_by_week', 'P&L by week', 'days'],
      ['pnl_by_month', 'P&L by month', 'days'],
    ],
  },
  {
    title: 'Trade statistics',
    about: 'How the trades came out, one by one.',
    lines: [
      ['win_rate', 'Win rate', 'trades'],
      ['avg_win', 'Average win', 'wins'],
      ['avg_loss', 'Average loss', 'losses'],
      ['payoff_ratio', 'Payoff ratio', 'trades'],
      ['expectancy_trade', 'Expectancy', 'trades'],
      ['expectancy_day', 'Expectancy per day', 'days'],
      ['profit_factor', 'Profit factor', 'trades'],
      ['sqn', 'System Quality Number', 'trades'],
      ['largest_win_trade', 'Largest winning trade', 'trades'],
      ['largest_loss_trade', 'Largest losing trade', 'trades'],
      ['streak_win_trades', 'Win streak', 'trades'],
      ['streak_loss_trades', 'Loss streak', 'trades'],
      ['edge_ratio', 'Edge ratio', 'trades'],
      ['avg_holding_seconds', 'Average holding, seconds', 'trades'],
      ['streak_win_days', 'Longest run of winning days', 'days'],
      ['streak_loss_days', 'Longest run of losing days', 'days'],
      ['runs_test_p', 'Runs test p-value', 'days'],
    ],
  },
  {
    title: 'Risk-adjusted ratios',
    about: 'Return against the risk taken to make it.',
    lines: [
      ['sharpe', 'Sharpe', 'days'],
      ['sharpe_lo', 'Sharpe, Lo corrected', 'days'],
      ['sortino', 'Sortino', 'days'],
      ['calmar', 'Calmar', 'days'],
      ['omega_0', 'Omega at zero', 'days'],
      ['gain_to_pain', 'Gain to pain', 'days'],
      ['recovery_factor', 'Recovery factor', 'days'],
      ['ulcer_performance', 'Ulcer performance index', 'days'],
    ],
  },
  {
    title: 'Costs',
    about: 'What trading cost, and what it took from the gross.',
    lines: [
      ['charges', 'Charges', 'fills'],
      ['charges_by_component', 'Charges by component', 'fills'],
      ['cost_share_of_gross', 'Costs as a share of gross', 'fills'],
      ['cost_per_trade', 'Cost per trade', 'trades'],
      ['slippage_measured', 'Spread slippage', 'fills'],
      ['slippage_pct', 'Percentage slippage', 'fills'],
    ],
  },
]

export const RISK: readonly Section[] = [
  {
    title: 'Drawdowns',
    about: 'How far and how long the equity fell from its peaks.',
    lines: [
      ['max_drawdown', 'Maximum drawdown', 'days'],
      ['longest_drawdown', 'Longest drawdown', 'days'],
      ['time_under_water', 'Time under water', 'days'],
      ['drawdowns_top5', 'Five deepest drawdowns', 'days'],
      ['intraday_max_drawdown', 'Intraday maximum drawdown', 'seconds'],
      ['intraday_worst', 'Intraday worst', 'seconds'],
    ],
  },
  {
    title: 'Tail risk',
    about: 'The bad days: how bad, and how often.',
    lines: [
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
  },
  {
    title: 'Simulated',
    about: 'The trades drawn again in random order.',
    lines: [
      ['mc_max_drawdown_p50', 'Monte Carlo drawdown, median', 'trades'],
      ['mc_max_drawdown_p95', 'Monte Carlo drawdown, 95th percentile', 'trades'],
      ['mc_loss_streak_p95', 'Monte Carlo loss streak, 95th percentile', 'trades'],
    ],
  },
  {
    title: 'Ulcer index',
    about: 'Depth and length of the drawdowns together.',
    lines: [['ulcer_index', 'Ulcer index', 'days']],
  },
  {
    title: 'Market link',
    about: 'How the daily P&L moved with the market.',
    lines: [
      ['corr_index_oc', "Correlation with NIFTY's open to close", 'days'],
      ['corr_vix_change', "Correlation with India VIX's change", 'days'],
      ['beta_index', 'Beta to the index', 'days'],
    ],
  },
]

export const EDGE: readonly TileLine[] = [
  ['t_stat_nw', 't-statistic, Newey–West', 'days'],
  ['sharpe_se_lo', 'Sharpe standard error, Lo', 'days'],
  ['sharpe_se_mo', 'Sharpe standard error, Mertens–Opdyke', 'days'],
  ['psr_0', 'Probabilistic Sharpe against zero', 'days'],
  [PSR_BENCHMARK, 'Probabilistic Sharpe against your benchmark', 'days'],
  ['min_trl', 'Minimum track record length', 'days'],
  ['win_rate_ci', 'Win rate interval', 'trades'],
  ['family_trials', 'Family trials', 'trials'],
]
