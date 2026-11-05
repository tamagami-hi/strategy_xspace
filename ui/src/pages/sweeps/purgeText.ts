import type { AnalysisReport } from '../../api/types/analyses'
import type { KeptSplit, Trial } from '../../api/types/sweeps'
import { counted } from '../../format/counts'

const PURGE_LABELS = ['purged at the split', "held out from the first spanning trade's decision on"]
const WALK_FORWARD_ITEM = 'walk_forward.'

const DROPPED = "Trades dropped at the tested windows' ends"

export const PURGE_HEADER = 'Held out by the purge'
export const DROPPED_HEADER = "Dropped at the window's end"

export function purgedText(trial: Trial | undefined) {
  if (!trial?.metrics) {
    return ''
  }
  const label = trial.metrics.labels.find((each) => PURGE_LABELS.some((end) => each.endsWith(end)))
  const uncounted = trial.is_oos === true && trial.metrics.trades_dropped === undefined
  return label ?? (uncounted ? 'unknown' : 'none')
}

export function embargoText(split: KeptSplit | null | undefined) {
  const sessions = split?.embargo_sessions
  if (sessions === undefined) {
    return 'Embargo: unknown, this walk-forward was kept before its split named one'
  }
  if (sessions === 0) {
    return 'Embargo: 0 sessions'
  }
  return `Embargo: ${counted(sessions, 'sessions')} between each in-sample and its out-of-sample`
}

function walkForwardParams({ items }: AnalysisReport) {
  const [named] = Object.entries(items).filter(([name]) => name.startsWith(WALK_FORWARD_ITEM))
  return named?.[1].params
}

export function purgeReading(report: AnalysisReport) {
  const purge = walkForwardParams(report)?.purge
  return typeof purge === 'string' ? `Purge: ${purge}` : 'Purge: unknown, the report does not name it'
}

export function droppedReading(report: AnalysisReport) {
  const dropped = walkForwardParams(report)?.trades_dropped
  return typeof dropped === 'number' ? `${DROPPED}: ${dropped}` : `${DROPPED}: unknown, the report does not count them`
}
