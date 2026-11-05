import type { ChargeRowUsed, DayRow, LotSizeRowUsed, Metric, Metrics } from '../api/types'
import { counted, unitOf } from '../format/counts'
import { formatRupees } from '../format/rupees'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/results.module.css'
import { isGap, longestDrawdown } from './drawdown'
import { NEEDS_CAPITAL, PSR_BENCHMARK } from './metricList'

export const EXCL_BROKERAGE = 'excl. brokerage'
export const UNVERIFIED = 'charges from unverified rates'
export const SLIPPAGE_UNSET = 'slippage % not set'
export const NOT_YET = 'not computed yet'
const NEEDS_CAPITAL_TEXT = 'needs capital'
const NEEDS_BENCHMARK_TEXT = 'needs benchmark'
const NO_RATE_TEXT = 'no rate entered'
const PERCENT_PLACES = 2

export interface FamilyTrials {
  count: number
  exact: boolean
}

export interface TileBasis {
  capitalPaise: number | null
  days: DayRow[] | null
  trials: FamilyTrials | null
}

const NO_BASIS: TileBasis = { capitalPaise: null, days: null, trials: null }

interface TileView {
  label: string
  value: string
  sample: string
  more?: (string | null)[]
}

type TileLine = readonly [key: string, label: string, sample: string]

const BEFORE_KEPT: readonly TileLine[] = [
  ['net_pnl', 'Net P&L', 'days'],
  ['gross_pnl', 'Gross P&L', 'days'],
  ['charges', 'Charges', 'fills'],
  ['slippage_measured', 'Spread slippage', 'fills'],
  ['slippage_pct', 'Percentage slippage', 'fills'],
  ['trades', 'Trades', 'trades'],
  ['days_traded', 'Days traded', 'days'],
]

const BEFORE_LONGEST: readonly TileLine[] = [
  ['win_rate', 'Win rate', 'trades'],
  ['avg_win', 'Average win', 'wins'],
  ['avg_loss', 'Average loss', 'losses'],
  ['payoff_ratio', 'Payoff ratio', 'trades'],
  ['expectancy_trade', 'Expectancy', 'trades'],
  ['profit_factor', 'Profit factor', 'trades'],
  ['best_day', 'Best day', 'days'],
  ['worst_day', 'Worst day', 'days'],
  ['largest_win_trade', 'Largest winning trade', 'trades'],
  ['largest_loss_trade', 'Largest losing trade', 'trades'],
  ['max_drawdown', 'Maximum drawdown', 'days'],
]

const AFTER_LONGEST: readonly TileLine[] = [
  ['streak_win_trades', 'Win streak', 'trades'],
  ['streak_loss_trades', 'Loss streak', 'trades'],
  ['sharpe', 'Sharpe', 'days'],
  ['sortino', 'Sortino', 'days'],
  ['calmar', 'Calmar', 'days'],
]

export function metricOf(metrics: Metrics, key: string) {
  return (metrics as unknown as Record<string, Metric | undefined>)[key]
}

export function formatValue(value: number, unit: string) {
  if (unit === 'paise') {
    return formatRupees(value)
  }
  if (unit === 'ratio') {
    return `${(value * 100).toFixed(1)}%`
  }
  return unit === 'number' ? value.toFixed(2) : String(value)
}

export function valueText(metric: Metric) {
  if (metric.needs === 'capital') {
    return NEEDS_CAPITAL_TEXT
  }
  if (metric.needs === 'rate') {
    return NO_RATE_TEXT
  }
  if (metric.needs === 'benchmark') {
    return NEEDS_BENCHMARK_TEXT
  }
  return metric.value === null ? UNKNOWN : formatValue(metric.value, metric.unit)
}

export function absentText(key: string, capitalPaise: number | null) {
  if (key === PSR_BENCHMARK) {
    return NEEDS_BENCHMARK_TEXT
  }
  return NEEDS_CAPITAL.has(key) && capitalPaise === null ? NEEDS_CAPITAL_TEXT : NOT_YET
}

export function intervalText(metric: Metric) {
  if (metric.ci === undefined) {
    return null
  }
  const [low, high] = metric.ci
  return `${formatValue(low, metric.unit)} to ${formatValue(high, metric.unit)}`
}

function detailOf(key: string, metric: Metric, metrics: Metrics) {
  if (key === 'days_traded') {
    return `of ${counted(metrics.days_total.value, 'days')} covered`
  }
  if (key === 'net_pnl' && metrics.labels.includes(EXCL_BROKERAGE)) {
    return EXCL_BROKERAGE
  }
  if (metric.date) {
    return metric.date
  }
  if (metric.episode?.start) {
    const recovery = metric.episode.recovery ?? 'not yet recovered'
    return `${metric.episode.start} to ${metric.episode.trough ?? '?'}, ${recovery}`
  }
  return ''
}

function drawdownLines(metrics: Metrics, capitalPaise: number | null) {
  const depth = metrics.max_drawdown.value
  const share =
    capitalPaise === null
      ? `% ${NEEDS_CAPITAL_TEXT}`
      : depth === null
        ? null
        : `${((depth / capitalPaise) * 100).toFixed(PERCENT_PLACES)}% of capital`
  const { max_drawdown_trading_days: trading, max_drawdown_calendar_days: calendar } = metrics
  const over = trading.censored ? ', not yet over' : ''
  return [share, `${counted(trading.value, 'trading days')}, ${counted(calendar.value, 'calendar days')}${over}`]
}

function sharpeLines(metrics: Metrics, metric: Metric) {
  const required = metricOf(metrics, 'min_trl')?.value
  const short = typeof required === 'number' && metric.n < required
  return [`π ${valueText(metrics.pi)}`, short ? 'track record too short' : null]
}

function moreOf(key: string, metric: Metric, metrics: Metrics, basis: TileBasis) {
  const interval = intervalText(metric)
  const lines = [interval === null ? null : `interval ${interval}`]
  if (key === 'win_rate') {
    return [counted(metrics.avg_win.n, 'wins'), ...lines]
  }
  if (key === 'max_drawdown') {
    return drawdownLines(metrics, basis.capitalPaise)
  }
  return key === 'sharpe' ? [...lines, ...sharpeLines(metrics, metric)] : lines
}

function metricView([key, label, sample]: TileLine, metrics: Metrics, basis: TileBasis): TileView {
  const metric = metricOf(metrics, key)
  if (metric === undefined) {
    return { label, value: absentText(key, basis.capitalPaise), sample: '' }
  }
  const unset = key === 'slippage_pct' && metrics.labels.includes(SLIPPAGE_UNSET)
  const detail = detailOf(key, metric, metrics)
  return {
    label,
    value: unset ? 'unset' : valueText(metric),
    sample: `${counted(metric.n, sample)}${detail && ` · ${detail}`}`,
    more: moreOf(key, metric, metrics, basis),
  }
}

function keptView(days: DayRow[] | null): TileView {
  if (days === null) {
    return { label: 'Days kept', value: 'reading…', sample: '' }
  }
  const sessions = days.filter((day) => !isGap(day))
  const removed = sessions.filter((day) => !day.kept).map((day) => day.removed_by ?? "the strategy's filters")
  const named = [...new Set(removed)].map((filter) => `${filter} ${removed.filter((each) => each === filter).length}`)
  const gaps = days.length - sessions.length
  return {
    label: 'Days kept',
    value: `${sessions.length - removed.length} of ${sessions.length}`,
    sample: named.length > 0 ? `removed by ${named.join(', ')}` : 'no day removed',
    more: [gaps === 0 ? null : counted(gaps, 'gap days')],
  }
}

function longestView(days: DayRow[] | null): TileView {
  const label = 'Longest drawdown'
  if (days === null) {
    return { label, value: 'reading…', sample: '' }
  }
  const longest = longestDrawdown(days)
  if (longest === null) {
    return { label, value: 'none', sample: counted(days.length, 'days') }
  }
  const ending = longest.recovered ? 'recovered' : 'not yet recovered'
  return {
    label,
    value: counted(longest.days, 'trading days'),
    sample: `from ${longest.start} to ${longest.end}, ${ending}`,
  }
}

function trialsView(trials: FamilyTrials | null): TileView {
  const label = 'Family trials'
  if (trials === null) {
    return { label, value: UNKNOWN, sample: '' }
  }
  return {
    label,
    value: trials.exact ? String(trials.count) : `at least ${trials.count}`,
    sample: `${unitOf(trials.count, 'trials')} of this strategy, range and mode`,
  }
}

export function Tile({ label, value, sample, more = [] }: TileView) {
  return (
    <div className={styles.tile} role="group" aria-label={label}>
      <span className={styles.label}>{label}</span>
      <strong>{value}</strong>
      {sample && <span className={styles.sample}>{sample}</span>}
      {more.map((line) => line && <span key={line} className={styles.sample}>{line}</span>)}
    </div>
  )
}

export function Tiles({ metrics, basis = NO_BASIS }: { metrics: Metrics; basis?: TileBasis }) {
  const tile = (line: TileLine) => metricView(line, metrics, basis)
  const views = [
    ...BEFORE_KEPT.map(tile),
    keptView(basis.days),
    ...BEFORE_LONGEST.map(tile),
    longestView(basis.days),
    ...AFTER_LONGEST.map(tile),
    trialsView(basis.trials),
  ]
  return (
    <div className={styles.tiles} aria-label="Headline metrics">
      {views.map((view) => (
        <Tile key={view.label} {...view} />
      ))}
    </div>
  )
}

function lotsText(lots: LotSizeRowUsed[]) {
  const named = lots
    .filter((lot) => !lot.verified)
    .map((lot) => `${lot.lot_size}, ${lot.underlying} ${lot.instrument_kind}, from the expiry ${lot.first_expiry}`)
  if (named.length === 0) {
    return null
  }
  const rows = named.length === 1 ? 'Lot size from an unverified row' : 'Lot sizes from unverified rows'
  return `${rows}: ${named.join('; ')}`
}

function chargesText(metrics: Metrics, rows: ChargeRowUsed[]) {
  if (!metrics.labels.includes(UNVERIFIED)) {
    return null
  }
  const named = rows
    .filter((row) => !row.verified)
    .map((row) => `${row.component} (${row.exchange} ${row.instrument_kind}, ${row.side}, from ${row.effective_from})`)
  return `Charged from unverified rates${named.length > 0 ? `: ${named.join('; ')}` : ''}`
}

export function Unverified({ metrics, rows, lots }: { metrics: Metrics; rows: ChargeRowUsed[]; lots: LotSizeRowUsed[] }) {
  const named = [lotsText(lots), chargesText(metrics, rows)].filter((text) => text !== null)
  if (named.length === 0) {
    return null
  }
  return (
    <p role="note" className={styles.unverified}>
      {named.join('. ')}
    </p>
  )
}
