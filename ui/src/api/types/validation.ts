export interface ValidationFigure<T> {
  trials_total: number
  trials_left_out: number
  value: T | null
  unknown: string | null
}
export interface AdjustedPValue {
  trial_index: number
  t: number
  p_value: number
  holm: number
  benjamini_hochberg: number
  benjamini_yekutieli: number
}
export interface DeflatedSharpe {
  probability: number
  threshold: number
  sharpe: number
  benchmark: number
  trials: number
  effective_trials: number
  average_correlation: number | null
  sharpe_variance: number
  skew: number | null
  kurtosis: number | null
}
export interface BacktestLength {
  years: number
  years_available: number
  annual_sharpe: number
  effective_trials: number
}
export interface HaircutAdjustment {
  p_value: number
  sharpe: number
  haircut: number
}
export interface Haircut {
  t: number
  p_value: number
  bonferroni: HaircutAdjustment
  holm: HaircutAdjustment
  bhy: HaircutAdjustment
}
export interface THurdle {
  t: number
  hurdle: number
}
export interface Overfitting {
  pbo: number
  threshold: number
  groups: number
  combinations: number
}
export interface CpcvPaths {
  paths: number
  groups: number
  median: number
  spread: number | null
  below_zero: number
}
export interface Degradation {
  slope: number
  intercept: number
  in_sample_mean: number
  out_of_sample_mean: number
}
export interface Plateau {
  value: number
  neighbours: number
  possible: number
  median: number
  median_ratio: number | null
  positive_share: number
  worst: number
}
export interface ValidationScope {
  window: number | null
  trials_total: number
  trials_left_out: number
  family_trials: number
  family_left_out: number
  flat_trials: number
  sessions: number
  sessions_left_out: number
  sessions_per_year: number | null
  carries_positions?: boolean
  best: { trial_index: number; objective_value: number } | null
  adjusted_p_values: ValidationFigure<AdjustedPValue[]>
  deflated_sharpe: ValidationFigure<DeflatedSharpe>
  backtest_length: ValidationFigure<BacktestLength>
  haircut: ValidationFigure<Haircut>
  t_hurdle: ValidationFigure<THurdle>
  pbo: ValidationFigure<Overfitting>
  degradation: ValidationFigure<Degradation>
  out_of_sample_loss: ValidationFigure<number>
  cpcv_paths?: ValidationFigure<CpcvPaths>
  plateau: ValidationFigure<Plateau>
}
export interface Validation {
  sharpe_basis: string
  objective: string
  scopes: ValidationScope[]
}
