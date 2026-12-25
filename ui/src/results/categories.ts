import { PSR_BENCHMARK } from './metricList'
import type { TileLine } from './tileViews'

export interface Section {
  title: string
  about: string
  lines: readonly TileLine[]
}

export const COSTS: Section = {
  title: 'What trading cost',
  about: 'Every charge, and the slippage between the price seen and the price met.',
  lines: [
    ['charges', 'Charges', 'fills'],
    ['cost_per_trade', 'Charges and slippage of an average trade', 'trades'],
    ['cost_share_of_gross', 'Charges and slippage as a share of the profit before charges', 'fills'],
  ],
}

export const ENGINE_SECTIONS: readonly Section[] = [
  {
    title: 'What it made',
    about: 'What the view made, over the days it kept.',
    lines: [
      ['net_pnl', 'Net profit', 'days'],
      ['gross_pnl', 'Profit at the prices filled, before charges', 'days'],
      ['net_pnl_per_lot', 'Net profit per lot', 'lots'],
      ['best_day', 'Best day', 'days'],
      ['worst_day', 'Worst day', 'days'],
      ['avg_day', 'Average day', 'days'],
      ['win_days_share', 'Share of winning days', 'days traded'],
      ['days_traded', 'Days traded', 'days'],
      ['days_kept', 'Days kept', 'days'],
      ['pi', 'Share of days traded', 'days'],
    ],
  },
  {
    title: 'How the trades came out',
    about: 'The trades, one by one.',
    lines: [
      ['trades', 'Trades', 'trades'],
      ['win_rate', 'Win rate', 'trades'],
      ['win_rate_ci', 'Win rate, its likely range', 'trades'],
      ['avg_win', 'Average win', 'wins'],
      ['avg_loss', 'Average loss', 'losses'],
      ['payoff_ratio', 'Average win over average loss (payoff ratio)', 'trades'],
      ['expectancy_trade', 'Average trade (expectancy)', 'trades'],
      ['profit_factor', 'Profit factor', 'trades'],
      ['largest_win_trade', 'Largest winning trade', 'trades'],
      ['largest_loss_trade', 'Largest losing trade', 'trades'],
      ['streak_win_trades', 'Longest winning run, trades', 'trades'],
      ['streak_loss_trades', 'Longest losing run, trades', 'trades'],
      ['avg_holding_seconds', 'Average time held', 'trades'],
      ['edge_ratio', 'Best open profit over worst open loss (edge ratio)', 'trades'],
      ['sqn', 'System Quality Number', 'trades'],
      ['runs_test_p', 'Do wins and losses come in runs? (runs test p-value)', 'trades'],
    ],
  },
  {
    title: 'Return for the risk taken',
    about: 'What was made against how much it moved or fell.',
    lines: [
      ['sharpe', 'Sharpe ratio', 'days'],
      ['sharpe_lo', 'Sharpe ratio, allowing for linked days (Lo)', 'days'],
      ['sortino', 'Sortino ratio', 'days'],
      ['calmar', 'Calmar ratio', 'days'],
      ['gain_to_pain', 'Gain to pain', 'days'],
      ['recovery_factor', 'Net profit over the biggest fall (recovery factor)', 'days'],
      ['ulcer_performance', 'Return over the depth and length of falls (ulcer performance index)', 'days'],
    ],
  },
  {
    title: 'Is it more than luck?',
    about: 'Whether the average day could be luck alone.',
    lines: [
      ['psr_0', 'Chance that the true Sharpe ratio is above zero', 'days'],
      [PSR_BENCHMARK, 'Chance that it beats your benchmark Sharpe ratio', 'days'],
      ['min_trl', 'Days needed to be sure of this Sharpe ratio', 'days'],
      ['family_trials', 'Versions of the strategy tried', 'trials'],
      ['t_stat_nw', 't-statistic of the average day (Newey–West)', 'days'],
      ['sharpe_se_lo', 'Error of the daily Sharpe ratio (Lo)', 'days'],
      ['sharpe_se_mo', 'Error of the daily Sharpe ratio (Mertens–Opdyke)', 'days'],
    ],
  },
  {
    title: 'How far it fell',
    about: 'How far and how long the profit stood below its best so far.',
    lines: [
      ['max_drawdown', 'Biggest fall', 'days'],
      ['longest_drawdown', 'Longest fall', 'days'],
      ['time_under_water', 'Share of days spent below the best so far', 'days'],
      ['drawdowns_top5', 'Five deepest falls', 'days'],
      ['intraday_max_drawdown', 'Biggest fall counting every moment', 'seconds'],
      ['intraday_worst', 'Worst open loss inside one day', 'days'],
      ['ulcer_index', 'Depth and length of falls together (ulcer index)', 'days'],
      ['mc_max_drawdown_p50', 'Biggest fall, trades shuffled, the middle case', 'trades'],
      ['mc_max_drawdown_p95', 'Biggest fall, trades shuffled, 1 time in 20', 'trades'],
      ['mc_loss_streak_p95', 'Longest losing run, trades shuffled, 1 time in 20', 'trades'],
    ],
  },
  {
    title: 'The bad days',
    about: 'How bad they were, and how often they came.',
    lines: [
      ['var_95', 'One day in 20 loses more than (value at risk, 95%)', 'days'],
      ['var_99', 'One day in 100 loses more than (value at risk, 99%)', 'days'],
      ['es_95', 'Average of the worst 5% of days (expected shortfall, 95%)', 'days'],
      ['es_99', 'Average of the worst 1% of days (expected shortfall, 99%)', 'days'],
      ['cf_var_95', 'One day in 20, allowing for skew (Cornish–Fisher)', 'days'],
      ['tail_ratio', 'Best days over worst days (tail ratio)', 'days'],
      ['skew', 'Which side the extreme days fall on (skew)', 'days'],
      ['excess_kurtosis', 'How extreme the extreme days are (excess kurtosis)', 'days'],
      ['jarque_bera_p', 'Are the days spread normally? (Jarque–Bera p-value)', 'days'],
    ],
  },
  {
    title: 'How it moves with the market',
    about: 'The daily profit against NIFTY and India VIX.',
    lines: [
      ['corr_index_oc', "With NIFTY's move inside the day (correlation)", 'days'],
      ['corr_vix_change', "With India VIX's change (correlation)", 'days'],
      ['beta_index', 'For each 1% NIFTY moves (beta)', 'days'],
    ],
  },
  {
    title: 'Costs',
    about: 'What trading took out.',
    lines: [
      ...COSTS.lines,
      ['slippage_measured', 'Slippage met at the fills (measured slippage)', 'fills'],
      ['slippage_pct', 'Slippage charged by the percentage', 'fills'],
    ],
  },
]
