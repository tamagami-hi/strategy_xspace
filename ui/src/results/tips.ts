import type { TradeUnit } from '../api/types/positions'
import { countedNote } from '../format/positions'
import { BROKERAGE_FLOOR, EXCL_BROKERAGE } from './Tiles'

export const TRADE_FIGURES = new Set([
  'trades',
  'win_rate',
  'avg_win',
  'avg_loss',
  'payoff_ratio',
  'expectancy_trade',
  'profit_factor',
  'largest_win_trade',
  'largest_loss_trade',
  'streak_win_trades',
  'streak_loss_trades',
  'sqn',
  'win_rate_ci',
  'mc_max_drawdown_p50',
  'mc_max_drawdown_p95',
  'mc_loss_streak_p95',
  'runs_test_p',
  'edge_ratio',
  'avg_holding_seconds',
  'cost_per_trade',
  'net_pnl_per_lot',
])

export const TIPS: Record<string, string> = {
  net_pnl: 'What the view made after charges and slippage.',
  gross_pnl:
    'What the view made at its fill prices, so the measured slippage is inside it; before the charges and the slippage percentage.',
  charges: 'Brokerage, taxes and exchange charges paid on every fill.',
  slippage_measured: 'What the fills met against their seen price: the spread and the delay.',
  slippage_pct: "The strategy's slippage percentage of the premium, charged after the run.",
  trades: "Positions: each book's round trip from flat to flat, however many legs it held; its legs are counted beside.",
  days_traded: 'Days with at least one trade, of the days the range covers.',
  days_kept: 'Days the filters of this view kept, and which removed the rest.',
  win_rate: 'The share of positions that made money.',
  avg_win: 'The mean net P&L of the winning positions.',
  avg_loss: 'The mean net P&L of the losing positions.',
  payoff_ratio: 'The average win over the average loss.',
  expectancy_trade: 'What a position made on average, after costs.',
  expectancy_day: 'What a session made on average, after costs, a day without a trade counted as 0.',
  profit_factor: 'Gross profits over gross losses: above 1 makes money.',
  best_day: 'The day with the highest net P&L.',
  worst_day: 'The day with the lowest net P&L.',
  largest_win_trade: 'The single position that made the most.',
  largest_loss_trade: 'The single position that lost the most.',
  max_drawdown: 'The deepest fall of the equity from a peak, and how long it lasted.',
  longest_drawdown: 'The longest time the equity stayed below a peak.',
  streak_win_trades: 'The most winning positions in a row.',
  streak_loss_trades: 'The most losing positions in a row.',
  sharpe: 'Mean daily return over its spread, a year: needs capital.',
  sortino: 'Like Sharpe, counting only the spread of losing days.',
  calmar: 'The yearly return over the maximum drawdown.',
  family_trials: 'Every run, adjustment and sweep trial of this strategy, range and mode.',
  net_pnl_per_lot: "Net P&L for each lot traded, a position's lots counted as its whole copies: the largest number that divides every leg's lots.",
  charges_by_component: 'The charges split by what they were for.',
  pnl_by_week: 'Net P&L summed by ISO week.',
  pnl_by_month: 'Net P&L summed by month.',
  pi: 'The share of the sessions in the range that the strategy traded.',
  sqn: "Van Tharp's System Quality Number: expectancy over its spread, scaled by positions.",
  avg_day: 'The mean net P&L of a session, a day without a trade counted as 0.',
  win_days_share: 'The share of days traded that made money.',
  intraday_worst: 'The lowest open P&L seen inside any day.',
  time_under_water: 'The share of days the equity stood below its last peak.',
  drawdowns_top5: 'The five deepest falls from a peak, with their dates.',
  intraday_max_drawdown: 'The deepest fall of the equity from its peak, second by second.',
  sharpe_lo: "Sharpe with Lo's correction for days that resemble each other.",
  omega_0: 'Gains over losses around zero, over every day.',
  gain_to_pain: 'Net P&L over the sum of the losing months.',
  recovery_factor: 'Net P&L over the maximum drawdown.',
  ulcer_index: 'The depth and length of drawdowns together, as one number.',
  ulcer_performance: 'Return over the ulcer index.',
  t_stat_nw: 'How many standard errors the mean daily P&L is from zero, Newey–West.',
  sharpe_se_lo: "The Sharpe ratio's standard error, by Lo.",
  sharpe_se_mo: "The Sharpe ratio's standard error, by Mertens and Opdyke, counting skew and tails.",
  psr_0: 'The probability that the true Sharpe is above zero.',
  psr_benchmark: 'The probability that the true Sharpe is above the benchmark you set.',
  min_trl: 'The days needed before this Sharpe could be told apart from zero.',
  win_rate_ci: "The win rate's 95% interval.",
  mc_max_drawdown_p50: 'The median deepest drawdown of the positions drawn again in random order.',
  mc_max_drawdown_p95: 'The 95th percentile of the same: a bad but plausible drawdown.',
  mc_loss_streak_p95: 'The 95th percentile of the longest losing streak, positions drawn again.',
  var_95: 'The daily loss exceeded on one day in twenty.',
  var_99: 'The daily loss exceeded on one day in a hundred.',
  es_95: 'The mean loss of the worst day in twenty.',
  es_99: 'The mean loss of the worst day in a hundred.',
  cf_var_95: 'Value at risk at 95%, corrected for skew and fat tails.',
  tail_ratio: 'The size of the best days over the worst days.',
  skew: 'Above zero: the big days are gains; below: they are losses.',
  excess_kurtosis: 'How much fatter the tails are than a normal curve.',
  jarque_bera_p: 'A small p-value says the daily P&L is not normal.',
  streak_win_days: 'The most winning days in a row.',
  streak_loss_days: 'The most losing days in a row.',
  runs_test_p: 'A small p-value says wins and losses cluster rather than alternate at random.',
  edge_ratio: "Favourable over adverse excursion of a position's legs together: above 1 means positions move your way first.",
  avg_holding_seconds: 'How long a position stayed open, from its first entry to its last exit, on average.',
  cost_share_of_gross: 'Charges and slippage as a share of gross P&L.',
  cost_per_trade: 'Charges and slippage per position.',
  corr_index_oc: "How the daily P&L moved with NIFTY's open to close.",
  corr_vix_change: "How the daily P&L moved with India VIX's daily change.",
  beta_index: "How much the daily P&L moved, in rupees, for each 1% of NIFTY's open to close.",
}

const BY_LEG_TIPS: Record<string, string> = {
  trades: 'Round trips: each leg entered and exited counts once.',
  win_rate: 'The share of trades that made money.',
  avg_win: 'The mean net P&L of the winning trades.',
  avg_loss: 'The mean net P&L of the losing trades.',
  expectancy_trade: 'What a trade made on average, after costs.',
  largest_win_trade: 'The single trade that made the most.',
  largest_loss_trade: 'The single trade that lost the most.',
  streak_win_trades: 'The most winning trades in a row.',
  streak_loss_trades: 'The most losing trades in a row.',
  net_pnl_per_lot: 'Net P&L for each lot traded.',
  sqn: "Van Tharp's System Quality Number: expectancy over its spread, scaled by trades.",
  mc_max_drawdown_p50: 'The median deepest drawdown of the trades drawn again in random order.',
  mc_loss_streak_p95: 'The 95th percentile of the longest losing streak, trades drawn again.',
  edge_ratio: 'Favourable over adverse excursion: above 1 means trades move your way first.',
  avg_holding_seconds: 'How long a trade stayed open, on average.',
  cost_per_trade: 'Charges and slippage per trade.',
}

const CHARGES_EXCL_BROKERAGE = 'Taxes and exchange charges paid on every fill; this view charged no brokerage.'
const CHARGES_FLOOR =
  'Brokerage, taxes and exchange charges paid on every fill; brokerage counts one order where no freeze quantity was in force, so it may be more.'

export function tipOf(key: string, labels: readonly string[] = [], unit: TradeUnit = 'positions') {
  if (key === 'charges' && labels.includes(EXCL_BROKERAGE)) {
    return CHARGES_EXCL_BROKERAGE
  }
  if (key === 'charges' && labels.includes(BROKERAGE_FLOOR)) {
    return CHARGES_FLOOR
  }
  if (!TRADE_FIGURES.has(key)) {
    return TIPS[key]
  }
  const base = unit === 'legs' ? (BY_LEG_TIPS[key] ?? TIPS[key]) : TIPS[key]
  return `${base} ${countedNote(unit)}`
}
