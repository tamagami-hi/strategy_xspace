import type { Applied, RunAnalysis, RunDetail } from '../api/types'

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
