import type { Job, Metrics } from '../types'

export interface JobTarget {
  run_id?: string
  sweep_id?: string
  analysis_id?: string
}
export interface JobProgress {
  days_done?: number
  days_total?: number
  days_traded?: number
  trials_done?: number
  trials_total?: number
}
export interface JobRow extends Omit<Job, 'target' | 'progress'> {
  target: JobTarget
  progress: JobProgress | null
  started_ts?: number | null
  finished_ts?: number | null
}
export interface RunSummary {
  id: string
  name: string
  strategy: { id: string; name: string; version: number }
  date_from: string
  date_to: string
  status: string
  days_done: number | null
  days_total: number | null
  metrics: Metrics | null
}
export interface SharedRun {
  run_id: string
  name: string
  owner: { username: string }
  strategy_name: string
  shared_ts: number
  metrics: Metrics | null
}
