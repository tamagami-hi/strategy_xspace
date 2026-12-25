import type { AnalysisItem, AnalysisReport } from '../../api/types/analyses'
import { counted } from '../../format/counts'
import { UNKNOWN } from '../../format/unknown'
import { percentOf, wholeRupees } from '../summary/words'

type Items = AnalysisReport['items']
type Bound = number | null

interface Asked {
  name: string
  keys: readonly string[]
  sure: string
}

const ASKED: readonly Asked[] = [
  { name: 'Net profit', keys: ['bootstrap.net_pnl', 'scorecard.net_pnl'], sure: '95%' },
  { name: 'Sharpe ratio', keys: ['scorecard.sharpe', 'bootstrap.sharpe'], sure: '95%' },
  { name: 'Calmar ratio', keys: ['scorecard.calmar', 'bootstrap.calmar'], sure: '95%' },
  { name: 'Biggest fall', keys: ['montecarlo.days.max_drawdown', 'bootstrap.max_drawdown'], sure: '90%' },
]
const REAL: Record<string, string> = { 'montecarlo.days.max_drawdown': 'scorecard.max_drawdown' }
const RATIO_PLACES = 2
const NO_LIMIT = 'no limit'

export interface Likely {
  name: string
  value: string
  range: string
  sure: string
  days: number | null
}

function amount(value: number, unit = '') {
  if (unit.startsWith('paise')) {
    return wholeRupees(value)
  }
  if (unit === 'days') {
    return counted(value, 'days')
  }
  return unit === 'probability' ? percentOf(value) : value.toFixed(RATIO_PLACES)
}

export function plainValue({ value, unit }: AnalysisItem) {
  return value === null ? UNKNOWN : amount(value, unit)
}

export function boundsOf({ ci, params }: AnalysisItem): Bound[] | null {
  const open = params?.bounds
  const readable = Array.isArray(open) && open.length === 2 && open.some((bound) => typeof bound === 'number')
  return ci ?? (readable ? (open as Bound[]) : null)
}

export function plainRange(item: AnalysisItem) {
  const bounds = boundsOf(item)
  if (bounds === null) {
    return null
  }
  const [low, high] = bounds.map((bound) => (bound === null ? NO_LIMIT : amount(bound, item.unit)))
  return `${low} to ${high}`
}

function whyNone({ params, needs }: AnalysisItem) {
  if (needs) {
    return `needs ${needs}`
  }
  return typeof params?.reason === 'string' ? params.reason : UNKNOWN
}

export function likelyRows(items: Items): Likely[] {
  return ASKED.flatMap(({ name, keys, sure }) => {
    const key = keys.find((each) => items[each] !== undefined)
    if (key === undefined) {
      return []
    }
    const item = items[key]
    const range = plainRange(item)
    return [
      {
        name,
        value: plainValue(items[REAL[key]] ?? item),
        range: range ?? whyNone(item),
        sure: range === null ? '' : sure,
        days: item.n ?? null,
      },
    ]
  })
}

function shareOf(item: AnalysisItem | undefined) {
  return typeof item?.value === 'number' ? percentOf(item.value, 0) : null
}

export function lossFollowsLoss(items: Items) {
  const afterLoss = shareOf(items['dependence.loss_after_loss'])
  const afterWin = shareOf(items['dependence.loss_after_win'])
  if (afterLoss === null || afterWin === null) {
    return null
  }
  return `After a losing day the next traded day lost ${afterLoss} of the time. After a winning day it lost ${afterWin} of the time.`
}
