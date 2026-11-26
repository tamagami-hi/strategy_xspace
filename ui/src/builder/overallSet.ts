import { type Draft, straddle } from './draft'

const MORE_FIELDS: readonly (keyof Draft)[] = [
  'hybridMode',
  'dailyMaxLoss',
  'dailyMaxProfit',
  'overallCheckOn',
  'overallReentryKind',
  'squareOff',
  'trailToBreakeven',
]

export function isMoreOverallSet(draft: Draft) {
  const start = straddle()
  return MORE_FIELDS.some((field) => draft[field] !== start[field])
}

export function hasOverallStop({ overallStopKind, overallStop }: Pick<Draft, 'overallStopKind' | 'overallStop'>) {
  return overallStopKind !== 'none' && overallStop.trim() !== ''
}
