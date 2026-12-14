import type { Metric, Metrics } from '../api/types'
import { HelpTip } from '../components/Tooltip'
import { spanText } from '../format/duration'
import { partName } from '../format/causes'
import { formatRupees } from '../format/rupees'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/tiles.module.css'
import { NEEDS_CAPITAL, PSR_BENCHMARK } from './metricList'

export const EXCL_BROKERAGE = 'excl. brokerage'
export const BROKERAGE_FLOOR = 'brokerage at least: no freeze quantity in force'
export const UNVERIFIED = 'charges from unverified rates'
export const SLIPPAGE_UNSET = 'slippage % not set'
export const NOT_YET = 'not computed yet'
export const NEEDS_CAPITAL_TEXT = 'needs capital'
const NEEDS_BENCHMARK_TEXT = 'needs benchmark'
const NO_RATE_TEXT = 'no rate entered'
const INDEX_BETA = 'beta_index'
const TIMES = new Set(['profit_factor', 'payoff_ratio'])
const DAYS_PLACES = 1
const PAISE_PER_INDEX = 'paise_per_index'
const PERCENT = 100

export interface TileView {
  label: string
  value: string
  sample: string
  more?: (string | null)[]
  tip?: string
  tone?: 'gain' | 'loss' | 'unknown'
  long?: boolean
}

export function metricOf(metrics: Metrics, key: string): Metric | undefined {
  const metric = (metrics as unknown as Record<string, Metric | undefined>)[key]
  if (metric === undefined) {
    return undefined
  }
  if (key === INDEX_BETA) {
    return { ...metric, unit: PAISE_PER_INDEX }
  }
  return TIMES.has(key) ? { ...metric, unit: 'number' } : metric
}

export function formatValue(value: number, unit: string) {
  if (unit === 'paise') {
    return formatRupees(value)
  }
  if (unit === PAISE_PER_INDEX) {
    return `${formatRupees(value / PERCENT)} per 1%`
  }
  if (unit === 'ratio') {
    return `${(value * PERCENT).toFixed(1)}%`
  }
  if (unit === 'seconds') {
    return spanText(value)
  }
  if (unit === 'days') {
    return `${value.toFixed(DAYS_PLACES)} days`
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

export function isOpen(metric: Metric) {
  const value: unknown = metric.value
  if (metric.needs !== undefined) {
    return false
  }
  const parts = typeof value === 'object' && value !== null && !Array.isArray(value) ? Object.values(value) : []
  return value === null || parts.includes(null)
}

export function intervalText(metric: Metric) {
  if (metric.ci === undefined) {
    return null
  }
  const [low, high] = metric.ci
  return `${formatValue(low, metric.unit)} to ${formatValue(high, metric.unit)}`
}

interface Episode {
  depth: number
  start?: string | null
  trough?: string | null
  recovery?: string | null
  trading_days?: number
}

function isEpisode(part: unknown): part is Episode {
  return typeof part === 'object' && part !== null && typeof (part as Episode).depth === 'number'
}

function episodeText(part: Episode) {
  const days = part.trading_days === undefined ? '' : `, ${part.trading_days} trading days`
  const ending = part.recovery ? `recovered ${part.recovery}` : 'not yet recovered'
  return `${formatRupees(part.depth)} from ${part.start ?? '?'} to ${part.trough ?? '?'}${days}, ${ending}`
}

function partText(part: unknown, unit: string) {
  if (part === null) {
    return UNKNOWN
  }
  if (typeof part === 'number') {
    return formatValue(part, unit)
  }
  return isEpisode(part) ? episodeText(part) : JSON.stringify(part)
}

export function shownValue(metric: Metric) {
  const value: unknown = metric.value
  if (Array.isArray(value)) {
    return value.map((part) => partText(part, metric.unit)).join(value.some(isEpisode) ? '; ' : ', ')
  }
  if (typeof value === 'object' && value !== null) {
    return Object.entries(value)
      .map(([name, part]) => `${partName(name)} ${partText(part, metric.unit)}`)
      .join(', ')
  }
  return valueText(metric)
}

export function Tile({ label, value, sample, more = [], tip, tone, long: wide = false }: TileView) {
  const long = wide || value.length > 24
  return (
    <div className={styles.tile} role="group" aria-label={label} data-long={long || undefined}>
      <span className={styles.label}>
        {label}
        {tip && <HelpTip about={label} text={tip} />}
      </span>
      <strong data-tone={tone}>{value}</strong>
      {sample && <span className={styles.sample}>{sample}</span>}
      {more.map(
        (line) =>
          line && (
            <span key={line} className={styles.sample}>
              {line}
            </span>
          ),
      )}
    </div>
  )
}

export function TileGrid({ label, views }: { label: string; views: TileView[] }) {
  return (
    <div className={styles.tiles} aria-label={label}>
      {views.map((view) => (
        <Tile key={view.label} {...view} />
      ))}
    </div>
  )
}
