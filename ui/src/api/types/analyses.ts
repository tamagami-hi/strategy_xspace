import type { Unknowns } from './unknowns'
import type { Metrics } from '../types'

export interface AnalysisItem {
  value: number | null
  n?: number
  ci?: number[] | null
  method?: string
  seed?: string | null
  unit?: string
  error?: string
  needs?: string
  params?: Record<string, unknown>
}
export interface AnalysisReport {
  status: 'complete' | 'partial'
  scope?: { left_out?: string }
  items: Record<string, AnalysisItem>
  failed: string[]
  missing: { figures?: string[]; tables?: string[] }
}
export type TableValue = number | string | boolean | null
export type TableRow = Record<string, TableValue>
export interface AnalysisTable {
  name: string
  rows: TableRow[]
}
export interface AnalysisDetail {
  id: string
  status: string
  kind: string
  subject_kind: 'run' | 'sweep' | 'compare'
  subject_ids: string[]
  adjustment_id: string | null
  parameters: Record<string, unknown>
  seed: string | null
  starts_after_ts: number | null
  summary: { failed?: string[]; error?: string | null; figures?: unknown; tables?: unknown } | null
  figures: string[]
  tables: string[]
}
export interface NewAnalysis {
  subject_kind: AnalysisDetail['subject_kind']
  subject_ids: string[]
  adjustment_id?: string
  kind: string
  parameters: Record<string, unknown>
  seed?: string
}
export interface AnalysisCreated {
  analysis_id: string
  job_id: string
  starts_after_ts: number | null
}
export interface ComparedRun {
  run_id: string
  name: string
  view: string
  metrics: Metrics
  unknown?: Unknowns
}
export interface ComparedPair {
  run_a: string
  run_b: string
  value: number | null
  n: number
}
export interface Comparison {
  runs: ComparedRun[]
  dates: string[]
  daily: Record<string, (number | null)[]>
  filtered?: Record<string, string[]>
  only_in?: Record<string, string[]>
  correlations?: ComparedPair[]
}
