export interface PlanGap {
  plan: string
  instrument_kind: string
  from: string | null
}
export interface Cause {
  part: string
  fills?: number
  trades: number
  days: number
  first_day: string
  last_day: string
  follows?: string
  no_plan_row?: PlanGap[]
  engine?: string[]
}
export interface Unknowns {
  causes: Cause[]
  metrics: Record<string, number[]>
}
