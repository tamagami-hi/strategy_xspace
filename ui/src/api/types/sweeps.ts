import type { Metric } from '../types'
import type { ParamValue, RunFieldsBody } from './runs'
import type { Validation } from './validation'

export type SweepSearch = 'grid' | 'random'
export interface WalkForwardSplit {
  in_sample_days: number
  out_of_sample_days: number
  anchored: boolean
  step_days: number
}
export interface KeptSplit extends WalkForwardSplit {
  embargo_sessions?: number
}
export interface SearchFields {
  kind: SweepSearch
  objective: string
  samples?: number
  seed?: string
  split?: WalkForwardSplit
  cpcv_groups?: number
}
export interface SweepBody extends RunFieldsBody, SearchFields {
  strategy_id: string
  strategy_version: number
  name: string
}
export interface SweepCreated {
  sweep_id: string
  trials_total: number
  job_id: string
  starts_after_ts: number | null
}
export interface Trial {
  trial_index: number
  parameters: Record<string, ParamValue>
  metrics: (Record<string, Metric | undefined> & { labels: string[] }) | null
  run_id: string
  is_oos: boolean | null
  window: number | null
}
export interface Sweep {
  id: string
  kind: SweepSearch | 'walk_forward'
  search: SweepSearch
  status: string
  objective: string
  strategy: { id: string; name: string; version: number }
  parameters: Record<string, ParamValue[]>
  split?: KeptSplit | null
  trials_total: number
  trials_done: number
  lifetime_trials: number | null
  best_trial: Trial | null
  analysis_id: string | null
  validation?: Validation | null
}
export interface Axes {
  x: string
  y: string
  metric: string
}
export interface Surface {
  x: { name: string; values: ParamValue[] }
  y: { name: string; values: ParamValue[] }
  metric: string
  unit: Metric['unit']
  z: (number | null)[][]
  fixed: Record<string, ParamValue>
}
export interface Analysis {
  status: string
  starts_after_ts: number | null
  summary: { failed?: string[]; error?: string | null } | null
  figures: string[]
  tables: string[]
}
