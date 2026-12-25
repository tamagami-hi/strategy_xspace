import type { AnalysisItem } from '../api/types/analyses'
import { percentOfFraction } from '../builder/values'
import { counted, unitOf } from '../format/counts'
import { formatRupees } from '../format/rupees'
import { UNKNOWN } from '../format/unknown'
import { objectiveOf } from '../pages/sweeps/objectives'
import { measureText, percentText, significant, wholeOr } from './measureText'

const PAISE_UNIT = 'paise'
const RUPEE_UNIT = '₹'
const PROBABILITY_UNIT = 'probability'
const MULTIPLE_UNIT = 'multiple of'
const TURBULENT_UNIT = "share of the run's labelled days that were turbulent"
const SHARE_UNITS = new Set(['ratio', PROBABILITY_UNIT, 'fraction'])
const NAMED_UNITS = new Set(['persistence', 'correlation', 'p-value'])
const COUNTED_UNITS = new Set([
  'days',
  'regimes',
  'breaks',
  'sessions since the likeliest break',
  'positions',
  'legs',
  'adjustments',
])
const UNIT_WORDS: Record<string, string> = { positions: 'trades' }
const PLAIN_RATIOS = new Set(['bootstrap.calmar', 'bootstrap.profit_factor'])
const FLAG_UNIT = 'flag'
const PROMISED = new Set(['scorecard.sharpe', 'scorecard.calmar'])
const ALL_PROMISED = 'bootstrap.'
const SIMULATED_PROFITS = new Set(['montecarlo.days.final_pnl', 'montecarlo.resampled.final_pnl'])
const PAISE_PER_RUPEE = 100
const PERCENT = 100
const WHOLE_CAPITAL = 1

const BARE_METHODS: Record<string, string> = {
  montecarlo: 'the run drawn again, many times over',
  breaks: 'tests for where the daily P&L, or the underlying, changed',
  conditioning: "the days split by the volatility forecast for them, and the size set by it",
  options: "the option chain's implied volatility and India VIX against what was realised",
  smile: "implied volatility across the strikes of each day's chain",
}

interface Shown {
  show: (value: number) => string
  before?: string
  after?: (value: number) => string
}

function shareOf(name: string, unit: string): Shown | null {
  if (SHARE_UNITS.has(unit)) {
    return { show: PLAIN_RATIOS.has(name) ? significant : percentText }
  }
  if (unit.startsWith(PROBABILITY_UNIT)) {
    return { show: percentText, after: () => unit.slice(PROBABILITY_UNIT.length) }
  }
  return null
}

function moneyOf(unit: string): Shown | null {
  if (unit.startsWith(PAISE_UNIT)) {
    return { show: formatRupees, after: () => unit.slice(PAISE_UNIT.length) }
  }
  if (unit.startsWith(RUPEE_UNIT)) {
    return { show: (rupees) => formatRupees(rupees * PAISE_PER_RUPEE), after: () => unit.slice(RUPEE_UNIT.length) }
  }
  return null
}

function objectiveShown(unit: string): Shown | null {
  const objective = objectiveOf(unit)
  return objective ? { show: (value) => measureText(unit, value), after: () => `, ${objective.label}` } : null
}

function wordedOf(unit: string, n: number | undefined): Shown | null {
  if (unit === TURBULENT_UNIT) {
    const days = n === undefined ? 'the labelled days' : counted(n, 'labelled days')
    return { show: (share) => `${Math.round(share * PERCENT)}%`, after: () => ` of ${days} turbulent` }
  }
  if (unit === 'count') {
    return { show: wholeOr }
  }
  if (unit === FLAG_UNIT) {
    return { show: (value) => (value ? 'yes' : 'no') }
  }
  if (COUNTED_UNITS.has(unit)) {
    return { show: wholeOr, after: (value) => ` ${unitOf(value, UNIT_WORDS[unit] ?? unit)}` }
  }
  if (NAMED_UNITS.has(unit)) {
    return { show: significant, before: `${unit} ` }
  }
  if (unit.startsWith(MULTIPLE_UNIT)) {
    return { show: significant, after: () => ` times${unit.slice(MULTIPLE_UNIT.length)}` }
  }
  return null
}

function shownAs(name: string, { unit = '', n }: AnalysisItem): Shown {
  const known = moneyOf(unit) ?? shareOf(name, unit) ?? wordedOf(unit, n) ?? objectiveShown(unit)
  return known ?? { show: significant, after: () => (unit === '' ? '' : ` ${unit}`) }
}

function reasonOf({ params }: AnalysisItem) {
  return typeof params?.reason === 'string' ? params.reason : null
}

function absentText(item: AnalysisItem) {
  if (item.needs) {
    return `needs ${item.needs}`
  }
  const reason = item.error ?? reasonOf(item)
  return reason === null ? UNKNOWN : `${UNKNOWN}: ${reason}`
}

export function valueText(name: string, item: AnalysisItem) {
  if (item.value === null) {
    return absentText(item)
  }
  const { show, before = '', after } = shownAs(name, item)
  return `${before}${show(item.value)}${after?.(item.value) ?? ''}`
}

const UNBOUNDED = 'unbounded'

function openBounds({ params }: AnalysisItem): (number | null)[] | null {
  const bounds = params?.bounds
  const readable = Array.isArray(bounds) && bounds.length === 2
  return readable && bounds.every((bound) => bound === null || typeof bound === 'number') ? bounds : null
}

function boundsText(name: string, item: AnalysisItem, [low, high]: (number | null)[]) {
  const { show, after } = shownAs(name, item)
  const shown = (bound: number | null) => (bound === null ? UNBOUNDED : show(bound))
  const unit = high === null ? '' : (after?.(high) ?? '')
  return `${shown(low)} to ${shown(high)}${unit}`
}

export function intervalText(name: string, item: AnalysisItem) {
  if (SIMULATED_PROFITS.has(name)) {
    return ''
  }
  const bounds = item.ci ?? openBounds(item)
  if (bounds) {
    return boundsText(name, item, bounds)
  }
  const reason = item.value === null ? null : reasonOf(item)
  return reason ?? (PROMISED.has(name) || name.startsWith(ALL_PROMISED) ? UNKNOWN : '')
}

function ruinText(level: unknown) {
  if (typeof level !== 'number') {
    return ''
  }
  return level === WHOLE_CAPITAL
    ? 'ruin at equity reaching zero'
    : `ruin at a loss of ${percentOfFraction(level)}% of capital`
}

function pValueText(value: unknown) {
  return typeof value === 'number' ? `p-value ${significant(value)}` : ''
}

function said(text: unknown) {
  return typeof text === 'string' ? text : ''
}

const BY_TRADE = new Set([
  'sign_tests.win_rate',
  'sizing.kelly_discrete',
  'sizing.optimal_f',
  'bootstrap.trades',
  'bootstrap.win_rate',
  'bootstrap.avg_win',
  'bootstrap.avg_loss',
  'bootstrap.profit_factor',
  'bootstrap.expectancy_trade',
])
const COUNTED_BY_POSITION = 'counted by whole trade'
const COUNTED_BY_LEG = 'counted by leg: ask for this analysis again to count whole trades'

export function countedText(name: string, counted: unknown) {
  if (counted === 'positions') {
    return COUNTED_BY_POSITION
  }
  const byTrade = BY_TRADE.has(name) || (name.startsWith('montecarlo.') && !name.startsWith('montecarlo.days.'))
  return counted === 'legs' || byTrade ? COUNTED_BY_LEG : ''
}

export function methodText({ method = '', params }: AnalysisItem, name = '') {
  const notes = [
    ruinText(params?.ruin_level),
    pValueText(params?.p_value),
    said(params?.reading),
    said(params?.unbounded),
    said(params?.label),
    said(params?.clock),
    countedText(name, params?.counted),
    said(params?.short_windows),
    said(params?.unknown),
  ]
  return [BARE_METHODS[method] ?? method, ...notes].filter(Boolean).join('; ')
}
