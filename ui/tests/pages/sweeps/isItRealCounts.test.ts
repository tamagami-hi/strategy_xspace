import { describe, expect, it } from 'vitest'
import type { ValidationFigure, ValidationScope } from '../../../src/api/types/validation'
import { embargoText } from '../../../src/pages/sweeps/purgeText'
import { figureRows, flatText, scopeText, trialsText } from '../../../src/pages/sweeps/isItRealText'

const SPLIT = { in_sample_days: 2, out_of_sample_days: 1, anchored: false, step_days: 1 }

function figure<T>(value: T, trials = 1): ValidationFigure<T> {
  return { trials_total: trials, trials_left_out: 0, value, unknown: null }
}

function missing<T>(): ValidationFigure<T> {
  return { trials_total: 1, trials_left_out: 0, value: null, unknown: 'too_few_sessions' }
}

function scope(count: number, patch: Partial<ValidationScope> = {}): ValidationScope {
  return {
    window: null,
    trials_total: count,
    trials_left_out: 0,
    family_trials: count,
    family_left_out: 0,
    flat_trials: 0,
    sessions: count,
    sessions_left_out: 0,
    sessions_per_year: 100,
    best: null,
    adjusted_p_values: missing(),
    deflated_sharpe: missing(),
    backtest_length: missing(),
    haircut: missing(),
    t_hurdle: missing(),
    pbo: missing(),
    degradation: missing(),
    out_of_sample_loss: missing(),
    cpcv_paths: missing(),
    plateau: missing(),
    ...patch,
  }
}

function detail(found: ValidationScope, name: string) {
  return figureRows(found, null).find((row) => row.name === name)?.detail
}

function deflated(trials: number) {
  return figure({
    probability: 0.9,
    threshold: 0.95,
    sharpe: 0.1,
    benchmark: 0.05,
    trials,
    effective_trials: 1,
    average_correlation: null,
    sharpe_variance: 0.1,
    skew: null,
    kurtosis: null,
  })
}

function paths(count: number) {
  return figure({ paths: count, groups: count, median: 0.1, spread: null, below_zero: 0 })
}

function plateau(count: number) {
  return figure({ value: 1, neighbours: count, possible: count, median: 1, median_ratio: null, positive_share: 1, worst: 1 })
}

describe('the counts of the sweep page', () => {
  it('say one of a unit in the singular', () => {
    expect(trialsText(figure(1), 'this sweep')).toBe('1 trial of this sweep')
    expect(scopeText(scope(1))).toBe('1 trial; 1 trial in the family; 1 session; 100.0 sessions a year')
    expect(flatText(1)).toBe('1 flat trial counted as Sharpe 0')
    expect(detail(scope(1, { deflated_sharpe: deflated(1) }), 'Deflated Sharpe ratio')).toContain('1 trial, 1.0 effective')
    expect(detail(scope(1, { cpcv_paths: paths(1) }), 'CPCV out-of-sample paths')).toContain('1 path from 1 group')
    expect(detail(scope(1, { plateau: plateau(1) }), 'Plateau around the best trial')).toContain('1 of 1 neighbour,')
    const pbo = figure({ pbo: 0.5, threshold: 0.05, groups: 1, combinations: 1 })
    expect(detail(scope(1, { pbo }), 'Probability of backtest overfitting')).toContain('1 group, 1 combination;')
  })

  it('keep the plural and group a long count the Indian way', () => {
    expect(trialsText(figure(1, 1200), 'the family')).toBe('1,200 trials of the family')
    expect(scopeText(scope(1200))).toBe('1,200 trials; 1,200 trials in the family; 1,200 sessions; 100.0 sessions a year')
    expect(flatText(1200)).toBe('1,200 flat trials counted as Sharpe 0')
    expect(detail(scope(2, { deflated_sharpe: deflated(1200) }), 'Deflated Sharpe ratio')).toContain('1,200 trials, 1.0 effective')
    expect(detail(scope(2, { cpcv_paths: paths(1200) }), 'CPCV out-of-sample paths')).toContain('1,200 paths from 1,200 groups')
    expect(detail(scope(2, { plateau: plateau(1200) }), 'Plateau around the best trial')).toContain('1,200 of 1,200 neighbours')
  })

  it('name the left out beside the count', () => {
    const left = { ...scope(1), trials_left_out: 2, family_left_out: 0, sessions_left_out: 3 }
    expect(scopeText(left)).toBe('1 trial, 2 left out; 1 trial in the family; 1 session, 3 left out; 100.0 sessions a year')
  })

  it('count the embargo as every other count is', () => {
    expect(embargoText({ ...SPLIT, embargo_sessions: 1 })).toBe('Embargo: 1 session between each in-sample and its out-of-sample')
    expect(embargoText({ ...SPLIT, embargo_sessions: 1200 })).toBe('Embargo: 1,200 sessions between each in-sample and its out-of-sample')
  })
})
