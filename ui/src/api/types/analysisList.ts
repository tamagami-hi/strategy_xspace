import type { AnalysisDetail } from './analyses'

export interface AnalysisSubject {
  id: string
  name: string | null
}

export interface AnalysisListItem {
  id: string
  kind: string
  status: string
  subject_kind: AnalysisDetail['subject_kind']
  subjects: AnalysisSubject[]
  adjustment_id: string | null
  owner: { username: string }
  created_ts: number
  finished_ts: number | null
}
