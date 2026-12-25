import type { Metric, Metrics } from '../../api/types'
import { countText, counted } from '../../format/counts'
import { metricOf, BROKERAGE_FLOOR, EXCL_BROKERAGE, SLIPPAGE_UNSET } from '../Tiles'
import { type Span, ofManyYears } from './span'
import { atDate, dayName, numberIn, percentOf, wholeRupees } from './words'

const DAY_MS = 86_400_000
const DAYS_PER_MONTH = 30.44
const MONTHS_PER_YEAR = 12
const FEWEST_MONTHS = 2
const MOST_MONTHS = 24

export interface Verdict {
  line: string
  notes: string[]
}

function costsText(labels: string[]) {
  const brokerage = labels.includes(EXCL_BROKERAGE)
    ? 'after charges but before brokerage'
    : labels.includes(BROKERAGE_FLOOR)
      ? 'after charges, with some of the brokerage not known'
      : null
  const slippage = labels.includes(SLIPPAGE_UNSET) ? 'with no slippage percentage set' : null
  if (brokerage === null) {
    return slippage === null ? 'after all costs' : `after charges, ${slippage}`
  }
  return slippage === null ? brokerage : `${brokerage}, ${slippage}`
}

function spanOf(ran: Span | null, metrics: Metrics) {
  const months = ran === null ? 0 : Math.round((atDate(ran.to) - atDate(ran.from)) / DAY_MS / DAYS_PER_MONTH)
  if (months < FEWEST_MONTHS) {
    return counted(metrics.days_total.value, 'trading days')
  }
  if (months < MOST_MONTHS) {
    return `${months} months`
  }
  return `${Number((months / MONTHS_PER_YEAR).toFixed(1))} years`
}

function madeText(net: number, floored: boolean) {
  if (Math.round(net) === 0) {
    return 'It came out even'
  }
  if (net > 0) {
    return `It made ${floored ? 'at most ' : ''}${wholeRupees(net)}`
  }
  return `It lost ${floored ? 'at least ' : ''}${wholeRupees(-net)}`
}

function shareText(net: number, capitalPaise: number | null) {
  if (capitalPaise === null || Math.round(net) === 0) {
    return ''
  }
  const share = percentOf(Math.abs(net) / capitalPaise)
  return `, which is ${share} ${net > 0 ? 'on' : 'of'} ${wholeRupees(capitalPaise)}`
}

function dated(metric: Metric | undefined): { paise: number; date: string } | null {
  return numberIn(metric?.value) && metric.date ? { paise: metric.value, date: metric.date } : null
}

function dayNote(net: number, metrics: Metrics, withYear: boolean) {
  const best = dated(metricOf(metrics, 'best_day'))
  const worst = dated(metricOf(metrics, 'worst_day'))
  if (net > 0 && best !== null) {
    const share = best.paise > net ? 'more than all' : percentOf(best.paise / net, 0)
    const left = net - best.paise
    const without = left < 0 ? `it lost ${wholeRupees(-left)}` : `the profit is ${wholeRupees(left)}`
    return `The best day, ${dayName(best.date, withYear)}, made ${share} of it. Without that day ${without}.`
  }
  if (net <= 0 && worst !== null && worst.paise < 0) {
    return `The worst day, ${dayName(worst.date, withYear)}, lost ${wholeRupees(-worst.paise)}.`
  }
  return null
}

export function daysNote(metrics: Metrics) {
  const sharpe = metricOf(metrics, 'sharpe')
  const needed = metricOf(metrics, 'min_trl')
  if (sharpe === undefined || !numberIn(sharpe.value)) {
    return null
  }
  if (sharpe.value <= 0) {
    return 'The Sharpe ratio is not above zero, so more days alone would not prove it.'
  }
  if (needed === undefined || !numberIn(needed.value)) {
    return null
  }
  const days = countText(Math.ceil(needed.value))
  return sharpe.n < needed.value
    ? `Too early to be sure: ${counted(sharpe.n, 'days')} tested, about ${days} are needed.`
    : `Enough days for this Sharpe ratio: ${countText(sharpe.n)} tested, about ${days} were needed.`
}

export function verdictOf(metrics: Metrics, capitalPaise: number | null, ran: Span | null): Verdict {
  const span = spanOf(ran, metrics)
  if (metrics.trades.value === 0) {
    return { line: `No trade was made in ${span}.`, notes: [] }
  }
  const net: unknown = metrics.net_pnl.value
  if (!numberIn(net)) {
    return { line: 'The net profit of this view is unknown.', notes: [] }
  }
  const floored = metrics.labels.includes(BROKERAGE_FLOOR)
  const made = `${madeText(net, floored)} ${costsText(metrics.labels)}${shareText(net, capitalPaise)}`
  return {
    line: `${made} in ${span}.`,
    notes: [dayNote(net, metrics, ran === null || ofManyYears(ran)), daysNote(metrics)].filter((note) => note !== null),
  }
}
