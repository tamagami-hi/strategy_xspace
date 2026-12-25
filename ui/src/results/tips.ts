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
  net_pnl: 'The profit after charges and slippage.',
  gross_pnl:
    'What the view made at the prices filled, so the slippage met at the fills is inside it; before the charges and the slippage percentage.',
  charges: 'Brokerage, taxes and exchange charges paid on every fill.',
  slippage_measured: 'What the fills met against the price seen: the spread and the delay.',
  slippage_pct: "The strategy's slippage percentage of the premium, charged after the run.",
  trades: 'Trades opened and closed; the legs they held are counted beside.',
  days_traded: 'Days with at least one trade, of the days the range covers.',
  days_kept: 'Days the filters of this view kept, and which removed the rest.',
  win_rate: 'The share of trades that made money.',
  avg_win: 'The average net profit of the winning trades.',
  avg_loss: 'The average net loss of the losing trades.',
  payoff_ratio: 'The average win over the average loss.',
  expectancy_trade: 'What a trade made on average, after costs.',
  expectancy_day: 'What a day made on average, after costs, a day without a trade counted as 0.',
  profit_factor: 'All the winnings over all the losses: above 1 makes money.',
  best_day: 'The day with the highest net profit.',
  worst_day: 'The day with the lowest net profit.',
  largest_win_trade: 'The single trade that made the most.',
  largest_loss_trade: 'The single trade that lost the most.',
  max_drawdown: 'The deepest fall of the profit so far from its best, and how long it lasted.',
  longest_drawdown: 'The longest time the profit stayed below its best so far.',
  streak_win_trades: 'The most winning trades in a row.',
  streak_loss_trades: 'The most losing trades in a row.',
  sharpe: 'The average daily return over how much days stray from it, a year: needs capital.',
  sortino: 'Like the Sharpe ratio, counting only how far losing days stray.',
  calmar: 'The return of a year over the biggest fall.',
  family_trials: 'Every run, adjustment and sweep trial of this strategy, range and mode.',
  net_pnl_per_lot:
    "Net profit for each lot traded, a trade's lots counted as its whole copies: the largest number that divides every leg's lots.",
  charges_by_component: 'The charges split by what they were for.',
  pi: 'The share of the days in the range that the strategy traded.',
  sqn: "Van Tharp's System Quality Number: the average trade over how much trades stray from it, scaled by their count.",
  avg_day: 'The average net profit of a day, a day without a trade counted as 0.',
  win_days_share: 'The share of days traded that made money.',
  intraday_worst: 'The lowest open profit seen inside any day.',
  time_under_water: 'The share of days that ended below the best so far.',
  drawdowns_top5: 'The five deepest falls from a best so far. Their dates are in How far it fell, under Risk and confidence.',
  intraday_max_drawdown: 'The deepest fall of the profit so far from its best, second by second.',
  sharpe_lo: "The Sharpe ratio with Lo's correction for days that resemble each other.",
  omega_0: 'Gains over losses around zero, over every day.',
  gain_to_pain: 'Net profit over the sum of the losing months.',
  recovery_factor: 'Net profit over the biggest fall.',
  ulcer_index: 'The depth and length of the falls together, as one number.',
  ulcer_performance: 'The return over the ulcer index.',
  t_stat_nw: 'How many standard errors the average day is from zero, Newey–West.',
  sharpe_se_lo: 'How far the daily Sharpe ratio could be off, by Lo.',
  sharpe_se_mo: 'How far the daily Sharpe ratio could be off, by Mertens and Opdyke, counting skew and extreme days.',
  psr_0: 'The chance that the true Sharpe ratio is above zero (probabilistic Sharpe ratio).',
  psr_benchmark: 'The chance that the true Sharpe ratio is above the benchmark you set (probabilistic Sharpe ratio).',
  min_trl: 'The days needed before this Sharpe ratio could be told apart from zero (minimum track record length).',
  win_rate_ci: 'The win rate could really be anywhere in this range, 95 times in 100.',
  mc_max_drawdown_p50: 'The biggest fall with the trades drawn again in random order, half the time smaller, half the time bigger.',
  mc_max_drawdown_p95: 'The same, reached or passed 1 time in 20: a bad but likely enough fall.',
  mc_loss_streak_p95: 'The longest losing run with the trades drawn again, reached or passed 1 time in 20.',
  var_95: 'The loss of a day that is passed on one day in twenty.',
  var_99: 'The loss of a day that is passed on one day in a hundred.',
  es_95: 'The average of the worst day in twenty.',
  es_99: 'The average of the worst day in a hundred.',
  cf_var_95: 'The loss passed on one day in twenty, corrected for skew and extreme days.',
  tail_ratio: 'The size of the best days over the worst days.',
  skew: 'Above zero: the big days are gains; below: they are losses.',
  excess_kurtosis: 'How much more often extreme days come than on a normal curve.',
  jarque_bera_p: 'A small number says the days are not spread like a normal curve.',
  runs_test_p: 'A small number says wins and losses come in runs rather than at random.',
  edge_ratio: "How far trades went for you over how far they went against you, a trade's legs together: above 1 means they move your way first.",
  avg_holding_seconds: 'How long a trade stayed open, from its first entry to its last exit, on average.',
  cost_share_of_gross: 'Charges and slippage as a share of the profit before charges.',
  cost_per_trade: 'Charges and slippage over the number of trades.',
  corr_index_oc: "How the daily profit moved with NIFTY's open to close: 1 together, 0 not at all, -1 against it.",
  corr_vix_change: "How the daily profit moved with India VIX's daily change: 1 together, 0 not at all, -1 against it.",
  beta_index: "How much the daily profit moved, in rupees, for each 1% of NIFTY's open to close.",
}

const BY_LEG_TIPS: Record<string, string> = {
  trades: 'Round trips: each leg entered and exited counts once.',
  net_pnl_per_lot: 'Net profit for each lot traded.',
  edge_ratio: 'How far legs went for you over how far they went against you: above 1 means they move your way first.',
  avg_holding_seconds: 'How long a leg stayed open, on average.',
}

const CHARGES_EXCL_BROKERAGE = 'Taxes and exchange charges paid on every fill; this view charged no brokerage.'
const CHARGES_FLOOR =
  'Brokerage, taxes and exchange charges paid on every fill; brokerage counts one order where no freeze quantity was in force, so it may be more.'

export function methodOf(key: string, labels: readonly string[] = [], unit: TradeUnit = 'positions') {
  if (key === 'charges' && labels.includes(EXCL_BROKERAGE)) {
    return CHARGES_EXCL_BROKERAGE
  }
  if (key === 'charges' && labels.includes(BROKERAGE_FLOOR)) {
    return CHARGES_FLOOR
  }
  return unit === 'legs' ? (BY_LEG_TIPS[key] ?? TIPS[key]) : TIPS[key]
}

export function tipOf(key: string, labels: readonly string[] = [], unit: TradeUnit = 'positions') {
  const method = methodOf(key, labels, unit)
  return TRADE_FIGURES.has(key) ? `${method} ${countedNote(unit)}` : method
}
