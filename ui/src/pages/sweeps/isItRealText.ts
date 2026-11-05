import type { Metric } from '../../api/types'
import type {
  BacktestLength,
  CpcvPaths,
  Degradation,
  DeflatedSharpe,
  Haircut,
  HaircutAdjustment,
  Overfitting,
  Plateau,
  THurdle,
  ValidationFigure,
  ValidationScope,
} from '../../api/types/validation'
import { counted, partOf } from '../../format/counts'
import { UNKNOWN, known } from '../../format/unknown'
import { valueText } from '../../results/Tiles'

const REASONS: Record<string, string> = {
  trial_left_out: 'a trial was left out',
  objective_unknown: 'the objective is unknown for a trial',
  constant_series: 'a trial, half or path earned the same non-zero amount every session',
  too_few_sessions: 'too few sessions',
  too_few_trials: 'too few trials',
  too_many_splits: 'too many splits for the sessions',
  no_sharpe_error: "the Sharpe ratio's error could not be estimated",
  sharpe_not_positive: 'the Sharpe ratio is not positive',
  no_in_sample_spread: 'the in-sample results do not differ',
  off_the_grid: 'the best trial is off the parameter grid',
  no_neighbours: 'the best trial has no neighbours',
  groups_not_even: 'the number of groups is not even, so they cannot be halved',
  groups_above_sessions: 'fewer sessions than the groups they are split into',
  ragged_series: 'the trials do not share their sessions',
  no_p_value: 'the trials have no usable p-values',
  carries_positions: 'the daily series cannot purge a position held across a group edge, so a strategy that carries positions has no paths',
  not_kept: 'this sweep finished before this figure was kept',
}

export const FAMILY = 'the family'
export const OWN_TRIALS = 'this sweep'
const NO_BETTER_THAN_RANDOM = '0.5 means no better than random'
const CPCV = 'CPCV out-of-sample paths'
const CPCV_LINE = 'instead of one out-of-sample result, CPCV gives a spread of them'
const UNPURGED = 'unpurged: this strategy carries positions, and the daily series can drop whole sessions but never one trade'

export type Unit = Metric['unit'] | null

export interface FigureRow {
  name: string
  value: string
  against: string
  detail: string
  trials: string
}

type Shown = Pick<FigureRow, 'value' | 'against' | 'detail'>

function fixed(value: number, places = 3) {
  return value.toFixed(places)
}

function withLine(detail: string, line: string) {
  return [detail, line].filter(Boolean).join('; ')
}

export function reasonText(reason: string | null) {
  return reason === null ? UNKNOWN : `${UNKNOWN}: ${REASONS[reason] ?? reason}`
}

export function trialsText({ trials_total: total, trials_left_out: left }: ValidationFigure<unknown>, whose: string) {
  return `${counted(total, 'trials')} of ${whose}${left === 0 ? '' : `, ${left} left out`}`
}

export function sharpeText(daily: number, sessionsPerYear: number | null) {
  return sessionsPerYear === null ? `${fixed(daily)} daily` : `${fixed(daily * Math.sqrt(sessionsPerYear))} a year`
}

export function objectiveValue(value: number, unit: Unit) {
  return unit === null ? `${value} in the objective's unit` : valueText({ value, n: 0, unit })
}

function rowOf<T>(name: string, figure: ValidationFigure<T>, whose: string, read: (value: T) => Shown): FigureRow {
  const shown = figure.value === null ? { value: reasonText(figure.unknown), against: '', detail: '' } : read(figure.value)
  return { name, ...shown, trials: trialsText(figure, whose) }
}

function deflated(value: DeflatedSharpe, perYear: number | null): Shown {
  return {
    value: fixed(value.probability),
    against: `threshold ${fixed(value.threshold, 2)}`,
    detail: [
      `Sharpe ${sharpeText(value.sharpe, perYear)}`,
      `benchmark ${sharpeText(value.benchmark, perYear)}`,
      `${counted(value.trials, 'trials')}, ${fixed(value.effective_trials, 1)} effective`,
      `average correlation ${known(value.average_correlation, fixed)}`,
      `Sharpe variance ${fixed(value.sharpe_variance, 5)}`,
      `skew ${known(value.skew, fixed)}`,
      `kurtosis ${known(value.kurtosis, fixed)}`,
    ].join(', '),
  }
}

function length(value: BacktestLength): Shown {
  return {
    value: `${fixed(value.years, 2)} years needed`,
    against: `${fixed(value.years_available, 2)} years available`,
    detail: `annual Sharpe ${fixed(value.annual_sharpe)}, ${fixed(value.effective_trials, 1)} effective trials`,
  }
}

function adjustment(name: string, value: HaircutAdjustment, perYear: number | null) {
  const sharpe = sharpeText(value.sharpe, perYear)
  return `${name}: p ${fixed(value.p_value, 4)}, Sharpe ${sharpe}, haircut ${fixed(value.haircut)}`
}

function haircut(value: Haircut, perYear: number | null): Shown {
  return {
    value: `t ${fixed(value.t, 2)}, p ${fixed(value.p_value, 4)}`,
    against: '',
    detail: [
      adjustment('Bonferroni', value.bonferroni, perYear),
      adjustment('Holm', value.holm, perYear),
      adjustment('BHY', value.bhy, perYear),
    ].join('; '),
  }
}

function hurdle(value: THurdle): Shown {
  return { value: `t ${fixed(value.t, 2)}`, against: `hurdle ${fixed(value.hurdle, 1)}`, detail: '' }
}

function overfitting(value: Overfitting): Shown {
  return {
    value: fixed(value.pbo),
    against: `threshold ${fixed(value.threshold, 2)}`,
    detail: `${counted(value.groups, 'groups')}, ${counted(value.combinations, 'combinations')}; ${NO_BETTER_THAN_RANDOM}`,
  }
}

function degradation(value: Degradation, unit: Unit): Shown {
  return {
    value: `slope ${fixed(value.slope)}`,
    against: '',
    detail: [
      `intercept ${objectiveValue(value.intercept, unit)}`,
      `in-sample mean ${objectiveValue(value.in_sample_mean, unit)}`,
      `out-of-sample mean ${objectiveValue(value.out_of_sample_mean, unit)}`,
    ].join(', '),
  }
}

function cpcv({ paths, groups, median, spread, below_zero: belowZero }: CpcvPaths, perYear: number | null): Shown {
  return {
    value: `median Sharpe ${sharpeText(median, perYear)}`,
    against: '',
    detail: [
      `spread ${known(spread, (daily) => sharpeText(daily, perYear))}`,
      `${fixed(belowZero)} of paths below zero`,
      `${counted(paths, 'paths')} from ${counted(groups, 'groups')}`,
    ].join(', '),
  }
}

function cpcvRow(figure: ValidationScope['cpcv_paths'], perYear: number | null): FigureRow {
  const row =
    figure === undefined
      ? { name: CPCV, value: reasonText('not_kept'), against: '', detail: '', trials: '' }
      : rowOf(CPCV, figure, OWN_TRIALS, (value) => cpcv(value, perYear))
  return { ...row, detail: withLine(row.detail, CPCV_LINE) }
}

function plateau(value: Plateau, unit: Unit): Shown {
  return {
    value: objectiveValue(value.value, unit),
    against: '',
    detail: [
      partOf(value.neighbours, value.possible, 'neighbours'),
      `median ${objectiveValue(value.median, unit)}`,
      `median ratio ${known(value.median_ratio, fixed)}`,
      `${fixed(value.positive_share)} positive`,
      `worst ${objectiveValue(value.worst, unit)}`,
    ].join(', '),
  }
}

function ofCombinations<T>(scope: ValidationScope, read: (value: T) => Shown) {
  return (value: T): Shown => {
    const shown = read(value)
    return scope.carries_positions === true ? { ...shown, detail: withLine(shown.detail, UNPURGED) } : shown
  }
}

export function figureRows(scope: ValidationScope, unit: Unit): FigureRow[] {
  const perYear = scope.sessions_per_year
  return [
    rowOf('Deflated Sharpe ratio', scope.deflated_sharpe, FAMILY, (value) => deflated(value, perYear)),
    rowOf('Minimum backtest length', scope.backtest_length, FAMILY, length),
    rowOf('Sharpe haircut', scope.haircut, FAMILY, (value) => haircut(value, perYear)),
    rowOf('t-statistic hurdle', scope.t_hurdle, OWN_TRIALS, hurdle),
    rowOf('Probability of backtest overfitting', scope.pbo, OWN_TRIALS, ofCombinations(scope, overfitting)),
    rowOf('Performance degradation', scope.degradation, OWN_TRIALS, ofCombinations(scope, (value) => degradation(value, unit))),
    rowOf(
      'Probability of out-of-sample loss',
      scope.out_of_sample_loss,
      OWN_TRIALS,
      ofCombinations(scope, (value) => ({ value: fixed(value), against: '', detail: '' })),
    ),
    cpcvRow(scope.cpcv_paths, perYear),
    rowOf('Plateau around the best trial', scope.plateau, OWN_TRIALS, (value) => plateau(value, unit)),
  ]
}

function countOf(total: number, leftOut: number, name: string) {
  return `${counted(total, name)}${leftOut === 0 ? '' : `, ${leftOut} left out`}`
}

export function scopeText(scope: ValidationScope) {
  const perYear = scope.sessions_per_year === null ? 'sessions a year unknown' : `${fixed(scope.sessions_per_year, 1)} sessions a year`
  return [
    countOf(scope.trials_total, scope.trials_left_out, 'trials'),
    countOf(scope.family_trials, scope.family_left_out, 'trials in the family'),
    countOf(scope.sessions, scope.sessions_left_out, 'sessions'),
    perYear,
  ].join('; ')
}

export function bestText(best: ValidationScope['best'], unit: Unit) {
  return best === null ? `Best trial: ${UNKNOWN}` : `Best trial: ${best.trial_index}, ${objectiveValue(best.objective_value, unit)}`
}

export function flatText(flatTrials: number) {
  return flatTrials === 0 ? null : `${counted(flatTrials, 'flat trials')} counted as Sharpe 0`
}

export function basisText(basis: string) {
  return basis === 'pnl_no_risk_free_deduction' ? 'Sharpe ratios here are of the P&L, with no risk-free rate deducted.' : `Sharpe basis: ${basis}`
}
