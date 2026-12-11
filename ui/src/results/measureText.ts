import { countText } from '../format/counts'
import { formatRupees } from '../format/rupees'

const SIGNIFICANT_DIGITS = 4
const PERCENT = 100
const PERCENT_DIGITS = 3

const MONEY = new Set([
  'net_pnl',
  'gross_pnl',
  'net_pnl_per_lot',
  'mean_net_pnl',
  'median_net_pnl',
  'sd_net_pnl',
  'mean_daily_net_pnl',
  'out_of_sample_net_pnl',
  'final_pnl',
  'avg_win',
  'avg_loss',
  'avg_day',
  'best_day',
  'worst_day',
  'es_95',
  'expectancy_trade',
  'expectancy_day',
  'max_drawdown',
  'intraday_max_drawdown',
  'execution',
  'residual',
  'unread',
  'pct_slippage',
  'charges',
  'forward_paise',
])

const SHARES = new Set([
  'share',
  'share_of_net_pnl',
  'pi',
  'win_rate',
  'win_days_share',
  'psr_0',
  'ruin',
  'ruin_low',
  'ruin_high',
  'vix_rank',
  'vix_percentile',
  'atm_iv_rank',
  'atm_iv_percentile',
  'predicted_turbulent',
  'filtered_turbulent',
  'mae_share',
  'mfe_share',
  'captured_share',
  'share_of_zero',
  'mtm_share_of_margin',
])

export function significant(value: number) {
  return String(Number(value.toPrecision(SIGNIFICANT_DIGITS)))
}

export function wholeOr(value: number) {
  return Number.isInteger(value) ? countText(value) : significant(value)
}

export function percentText(value: number) {
  return `${Number((value * PERCENT).toPrecision(PERCENT_DIGITS))}%`
}

export function measureText(measure: string, value: number) {
  if (MONEY.has(measure)) {
    return formatRupees(value)
  }
  return SHARES.has(measure) ? percentText(value) : wholeOr(value)
}
