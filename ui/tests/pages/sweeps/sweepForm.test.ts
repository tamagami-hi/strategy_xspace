import { describe, expect, it } from 'vitest'
import { EMPTY_SWEEP, searchFields, sweepProblems, trialText, windowCount } from '../../../src/pages/sweeps/sweepForm'
import type { Plan } from '../../../src/pages/sweeps/parameters'

const PLAN: Plan = { parameters: [], adjustments: [], grid: 18, varies: true }
const READY = { ...EMPTY_SWEEP, objective: 'net_pnl' }
const WINDOWS = {
  ...READY,
  walkForward: true,
  inSample: '60',
  outOfSample: '20',
  stepDays: '20',
  windows: 'rolling' as const,
}

describe('the trial count', () => {
  it('is the grid for a grid search', () => {
    expect(trialText(READY, PLAN, 100)).toBe('18 trials')
    expect(trialText(READY, { ...PLAN, grid: 1 }, 100)).toBe('1 trial')
  })

  it('is the samples for a random search, out of the grid', () => {
    expect(trialText({ ...READY, search: 'random', samples: '5' }, PLAN, 100)).toBe('5 trials, drawn from 18 combinations')
    expect(trialText({ ...READY, search: 'random' }, PLAN, 100)).toBe('18 combinations to draw from')
  })

  it("counts a walk-forward's windows from the days the range has, each best run once out of sample", () => {
    expect(windowCount(WINDOWS, 100)).toBe(2)
    expect(trialText(WINDOWS, PLAN, 100)).toBe('18 trials in each of 2 windows, each best run once out of sample: 38 trials')
  })

  it('counts per window alone while the windows cannot be counted', () => {
    expect(trialText({ ...WINDOWS, stepDays: '' }, PLAN, 100)).toBe('18 trials in each window')
    expect(trialText(WINDOWS, PLAN, null)).toBe('18 trials in each window')
  })
})

describe('what keeps a sweep from starting', () => {
  it('has no default objective', () => {
    expect(sweepProblems(EMPTY_SWEEP, PLAN, 100)).toEqual(['Choose an objective'])
    expect(sweepProblems(READY, PLAN, 100)).toEqual([])
  })

  it('needs something to vary', () => {
    const fixed = { ...PLAN, grid: 1, varies: false }
    expect(sweepProblems(READY, fixed, 100)).toEqual(['No parameter takes more than one value, so there is nothing to sweep'])
  })

  it('refuses samples above the grid, and anything but a positive whole number', () => {
    const random = { ...READY, search: 'random' as const }
    const whole = 'Samples is a whole number from 1 to 18'
    expect(sweepProblems({ ...random, samples: '18' }, PLAN, 100)).toEqual([])
    expect(sweepProblems({ ...random, samples: '19' }, PLAN, 100)).toEqual([whole])
    expect(sweepProblems({ ...random, samples: '0' }, PLAN, 100)).toEqual([whole])
    expect(sweepProblems({ ...random, samples: '2.5' }, PLAN, 100)).toEqual([whole])
    expect(sweepProblems(random, PLAN, 100)).toEqual([whole])
  })

  it('takes an optional seed of an unsigned 64-bit integer', () => {
    const random = { ...READY, search: 'random' as const, samples: '3' }
    const problem = 'The seed is a whole number below 2^64'
    expect(sweepProblems({ ...random, seed: '18446744073709551615' }, PLAN, 100)).toEqual([])
    expect(sweepProblems({ ...random, seed: '18446744073709551616' }, PLAN, 100)).toEqual([problem])
    expect(sweepProblems({ ...random, seed: 'abc' }, PLAN, 100)).toEqual([problem])
  })

  it("needs a walk-forward's sizes and its kind, none assumed", () => {
    expect(sweepProblems({ ...READY, walkForward: true }, PLAN, 100)).toEqual([
      'The in-sample days are a positive whole number',
      'The out-of-sample days are a positive whole number',
      'The step days are a positive whole number',
      'Choose anchored or rolling',
    ])
    expect(sweepProblems(WINDOWS, PLAN, 100)).toEqual([])
  })

  it("says when the range's days hold no window", () => {
    expect(sweepProblems(WINDOWS, PLAN, 79)).toEqual(['The 79 days of the range hold no window of 80 days'])
    expect(sweepProblems(WINDOWS, PLAN, 80)).toEqual([])
    expect(sweepProblems(WINDOWS, PLAN, null)).toEqual([])
  })

  it('takes optional groups for PBO and CPCV, an even number the days and the limit of 20 can hold', () => {
    const problem = 'The groups for PBO and CPCV are an even number no larger than the days or 20'
    expect(sweepProblems({ ...WINDOWS, cpcvGroups: '10' }, PLAN, 100)).toEqual([])
    expect(sweepProblems({ ...WINDOWS, cpcvGroups: '9' }, PLAN, 100)).toEqual([problem])
    expect(sweepProblems({ ...WINDOWS, cpcvGroups: '102' }, PLAN, 100)).toEqual([problem])
    expect(sweepProblems({ ...WINDOWS, cpcvGroups: '20' }, PLAN, 100)).toEqual([])
    expect(sweepProblems({ ...WINDOWS, cpcvGroups: '22' }, PLAN, 100)).toEqual([problem])
    expect(sweepProblems({ ...WINDOWS, cpcvGroups: '22' }, PLAN, null)).toEqual([problem])
  })
})

describe('the search fields sent', () => {
  it('sends a grid alone', () => {
    expect(searchFields(READY)).toEqual({ kind: 'grid', objective: 'net_pnl' })
  })

  it('sends samples, and the seed as text only when given', () => {
    expect(searchFields({ ...READY, search: 'random', samples: '5' })).toEqual({ kind: 'random', objective: 'net_pnl', samples: 5 })
    expect(searchFields({ ...READY, search: 'random', samples: '5', seed: '12345' })).toEqual({
      kind: 'random',
      objective: 'net_pnl',
      samples: 5,
      seed: '12345',
    })
  })

  it("sends a walk-forward's split, and its groups only when given", () => {
    expect(searchFields(WINDOWS)).toEqual({
      kind: 'grid',
      objective: 'net_pnl',
      split: { in_sample_days: 60, out_of_sample_days: 20, anchored: false, step_days: 20 },
    })
    expect(searchFields({ ...WINDOWS, windows: 'anchored', cpcvGroups: '10' })).toMatchObject({
      split: { anchored: true },
      cpcv_groups: 10,
    })
  })
})
