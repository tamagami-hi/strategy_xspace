import type { AnalysisDetail } from '../api/types/analyses'
import { istTime } from '../format/time'

function startingText(what: string, startsTs: number | null) {
  return startsTs === null ? what : `${what}, starts after ${istTime(startsTs)}`
}

function queuedText(startsTs: number | null) {
  return startingText('analysis queued', startsTs)
}

export function noAnalysisText(subject: 'sweep' | 'view') {
  return `This ${subject} has no analysis.`
}

export function requestedText(startsTs: number | null) {
  return startingText('analysis requested', startsTs)
}

export function unfinishedText(status: string | null, startsTs: number | null) {
  if (status === 'queued') {
    return queuedText(startsTs)
  }
  return status === 'claimed' || status === 'running' ? 'analysis running' : null
}

export function endedText(status: string | null, summary: AnalysisDetail['summary'] | undefined) {
  if (status === 'cancelled') {
    return 'The analysis was cancelled'
  }
  return status === 'failed' ? (summary?.error ?? 'The analysis failed') : null
}
