import type { Applied, RunAnalysis, RunDetail } from '../api/types'

const MARGIN = 'margin'
const ATTRIBUTION = 'attribution'
const SHOWN_ELSEWHERE = new Set([MARGIN, ATTRIBUTION])

export function analysesOf(detail: RunDetail, adjustment: string | null, applied: Applied | null): RunAnalysis[] {
  const listed = detail.analyses.filter((each) => each.adjustment_id === adjustment)
  const fresh = applied?.analysis_id
  if (adjustment === null || applied?.adjustment_id !== adjustment || !fresh || listed.length > 0) {
    return listed
  }
  return [{ analysis_id: fresh, adjustment_id: adjustment, kind: 'full', status: 'queued' }]
}

export function newestOf(listed: RunAnalysis[]): RunAnalysis | null {
  return listed.findLast((each) => each.status === 'done') ?? listed.at(-1) ?? null
}

export function firstShownOf(listed: RunAnalysis[]): RunAnalysis | null {
  return newestOf(listed.filter((each) => !SHOWN_ELSEWHERE.has(each.kind))) ?? newestOf(listed)
}

export function marginOf(listed: RunAnalysis[]): RunAnalysis | null {
  return newestOf(listed.filter((each) => each.kind === MARGIN))
}

export function attributionOf(listed: RunAnalysis[]): RunAnalysis | null {
  return newestOf(listed.filter((each) => each.kind === ATTRIBUTION))
}
