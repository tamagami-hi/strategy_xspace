import type { Metrics } from '../../api/types'
import type { AnalysisItem, AnalysisReport } from '../../api/types/analyses'
import { counted } from '../../format/counts'
import { UNKNOWN, known } from '../../format/unknown'
import { percentOf, wholeRupees } from '../summary/words'

type Items = AnalysisReport['items']
type Bound = number | null

interface Asked {
  name: string
  keys: readonly string[]
}

const FALL = 'Biggest fall'
const ASKED: readonly Asked[] = [
  { name: 'Net profit', keys: ['bootstrap.net_pnl', 'scorecard.net_pnl'] },
  { name: 'Sharpe ratio', keys: ['scorecard.sharpe', 'bootstrap.sharpe'] },
  { name: 'Calmar ratio', keys: ['scorecard.calmar', 'bootstrap.calmar'] },
  { name: FALL, keys: ['montecarlo.days.max_drawdown', 'bootstrap.max_drawdown'] },
]
const SIMULATED = 'montecarlo.'
const SURE_OF_A_SIMULATION = '90%'
const SURE_OF_AN_INTERVAL = '95%'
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

export function plainValue({ value, unit, needs }: AnalysisItem) {
  if (value === null) {
    return needs ? `needs ${needs}` : UNKNOWN
  }
  return amount(value, unit)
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

export function reasonOf({ params, needs, error }: AnalysisItem) {
  if (needs) {
    return `needs ${needs}`
  }
  const said = error ?? params?.reason
  return typeof said === 'string' ? said : null
}

function sureOf(key: string) {
  return key.startsWith(SIMULATED) ? SURE_OF_A_SIMULATION : SURE_OF_AN_INTERVAL
}

export function likelyRows(items: Items, metrics: Metrics): Likely[] {
  return ASKED.flatMap(({ name, keys }) => {
    const key = keys.find((each) => items[each] !== undefined)
    if (key === undefined) {
      return []
    }
    const item = items[key]
    const range = plainRange(item)
    return [
      {
        name,
        value: name === FALL ? known(metrics.max_drawdown.value, wholeRupees) : plainValue(item),
        range: range ?? reasonOf(item) ?? UNKNOWN,
        sure: range === null ? '' : sureOf(key),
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
