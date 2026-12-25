import type { DayRow, Metric, Metrics } from '../api/types'
import type { Unknowns } from '../api/types/unknowns'
import { causesLine, causesOf, undefinedWhy } from '../format/causes'
import { counted, unitOf } from '../format/counts'
import { legsText, tradeUnit, tradeWord } from '../format/positions'
import { UNDEFINED } from '../format/undefinedFor'
import { UNKNOWN } from '../format/unknown'
import { longestDrawdown, sessionsOf } from './drawdown'
import { PSR_BENCHMARK } from './metricList'
import {
  BROKERAGE_FLOOR,
  EXCL_BROKERAGE,
  NEEDS_CAPITAL_TEXT,
  SLIPPAGE_UNSET,
  type TileView,
  absentText,
  intervalText,
  isOpen,
  metricOf,
  shownValue,
  valueText,
} from './Tiles'
import { tipOf } from './tips'

const PERCENT_PLACES = 2
const GAIN_LOSS = new Set([
  'net_pnl',
  'gross_pnl',
  'best_day',
  'worst_day',
  'expectancy_trade',
  'expectancy_day',
  'avg_day',
])

export interface FamilyTrials {
  count: number
  exact: boolean
}

export interface TileBasis {
  capitalPaise: number | null
  days: DayRow[] | null
  trials: FamilyTrials | null
  benchmarkSharpe?: number | null
  unknown?: Unknowns
}

export const NO_BASIS: TileBasis = { capitalPaise: null, days: null, trials: null }

export type TileLine = readonly [key: string, label: string, sample: string]

const FLOORED: Record<string, string> = { charges: 'at least', net_pnl: 'at most', charges_by_component: '' }
const BROKERAGE_AT_LEAST = 'brokerage at least'
const NET_FLOORED = 'with brokerage at least'

export function netBasis(metrics: { labels: string[] }) {
  if (metrics.labels.includes(EXCL_BROKERAGE)) {
    return EXCL_BROKERAGE
  }
  return metrics.labels.includes(BROKERAGE_FLOOR) ? NET_FLOORED : undefined
}

function floored(key: string, metrics: Metrics) {
  return key in FLOORED && metrics.labels.includes(BROKERAGE_FLOOR)
}

function boundOf(key: string, metric: Metric, metrics: Metrics, shown: string) {
  const bound = FLOORED[key]
  return floored(key, metrics) && bound && typeof metric.value === 'number' ? `${bound} ${shown}` : shown
}

function detailOf(key: string, metric: Metric, metrics: Metrics) {
  if (key === 'days_traded') {
    return `of ${counted(metrics.days_total.value, 'days')} covered`
  }
  if (key === 'net_pnl' && metrics.labels.includes(EXCL_BROKERAGE)) {
    return EXCL_BROKERAGE
  }
  if (floored(key, metrics)) {
    return BROKERAGE_AT_LEAST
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
  return [`traded on ${valueText(metrics.pi)} of the days`, short ? 'fewer days than it needs to be sure' : null]
}

function moreOf(key: string, metric: Metric, metrics: Metrics, basis: TileBasis) {
  const interval = intervalText(metric)
  const cause = isOpen(metric) ? (metric.cause ?? causesLine(basis.unknown, key)) : null
  const lines = [interval === null ? null : `interval ${interval}`, cause]
  if (key === 'win_rate') {
    return [counted(metric.value === null ? null : metrics.avg_win.n, 'wins'), ...lines]
  }
  if (key === 'max_drawdown') {
    return [...drawdownLines(metrics, basis.capitalPaise), cause]
  }
  return key === 'sharpe' ? [...lines, ...sharpeLines(metrics, metric)] : lines
}

const COUNTED_IN_WINS = new Set(['avg_win', 'avg_loss'])
const BY_LEG = 'counted by leg'

function tradesSample(metrics: Metrics) {
  return tradeUnit(metrics) === 'positions' ? (legsText(metrics.legs) ?? '') : BY_LEG
}

function countOf(key: string, metric: Metric, metrics: Metrics) {
  return COUNTED_IN_WINS.has(key) && metrics.win_rate.value === null ? null : metric.n
}

function metricView([key, label, sample]: TileLine, metrics: Metrics, basis: TileBasis): TileView {
  const metric = metricOf(metrics, key)
  if (metric === undefined) {
    return { label, value: absentText(key, basis.capitalPaise), sample: '' }
  }
  const unset = key === 'slippage_pct' && metrics.labels.includes(SLIPPAGE_UNSET)
  const detail = detailOf(key, metric, metrics)
  const isUndefined = undefinedWhy(key, metric, basis.unknown) !== null
  const units = sample === 'trades' ? tradeWord(metrics) : sample
  const shown = key === 'trades' ? counted(metric.value, units) : boundOf(key, metric, metrics, shownValue(metric))
  return {
    label,
    tone: isUndefined ? undefined : toneOf(key, metric),
    long: typeof metric.value === 'object' && metric.value !== null,
    value: unset ? 'unset' : isUndefined ? UNDEFINED : shown,
    sample:
      key === 'trades'
        ? tradesSample(metrics)
        : `${counted(countOf(key, metric, metrics), units)}${detail && ` · ${detail}`}`,
    more: moreOf(key, metric, metrics, basis),
  }
}

function keptView(days: DayRow[] | null): TileView {
  if (days === null) {
    return { label: 'Days kept', value: 'reading…', sample: '' }
  }
  const sessions = sessionsOf(days)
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

function longestView({ days, unknown }: TileBasis): TileView {
  const label = 'Longest drawdown'
  if (days === null) {
    return { label, value: 'reading…', sample: '' }
  }
  const longest = longestDrawdown(days)
  const sample = counted(sessionsOf(days).length, 'days')
  if (longest === UNKNOWN) {
    return { label, value: UNKNOWN, tone: UNKNOWN, sample, more: [causesOf(unknown, 'net_pnl')] }
  }
  if (longest === null) {
    return { label, value: 'none', sample }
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

export function toneOf(key: string, metric: Metric) {
  if (metric.needs === undefined && metric.value === null) {
    return 'unknown'
  }
  if (!GAIN_LOSS.has(key) || typeof metric.value !== 'number' || metric.value === 0) {
    return undefined
  }
  return metric.value > 0 ? 'gain' : 'loss'
}

export function metricTile(line: TileLine, metrics: Metrics, basis: TileBasis = NO_BASIS): TileView {
  const [key, label] = line
  const tip = tipOf(key, metrics.labels, tradeUnit(metrics))
  if (key === 'days_kept') {
    return { ...keptView(basis.days), label, tip }
  }
  if (key === 'longest_drawdown') {
    return { ...longestView(basis), label, tip }
  }
  if (key === 'family_trials') {
    return { ...trialsView(basis.trials), label, tip }
  }
  const named = key === PSR_BENCHMARK && basis.benchmarkSharpe != null ? `${label} of ${basis.benchmarkSharpe}` : label
  const view = metricView(line, metrics, basis)
  return { ...view, label: named, tip }
}

export function metricTiles(lines: readonly TileLine[], metrics: Metrics, basis: TileBasis = NO_BASIS) {
  return lines.map((line) => metricTile(line, metrics, basis))
}
