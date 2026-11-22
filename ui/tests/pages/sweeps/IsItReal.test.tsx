import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Sweep } from '../../../src/api/types/sweeps'
import type { Validation, ValidationScope } from '../../../src/api/types/validation'
import { IsItReal } from '../../../src/pages/sweeps/IsItReal'
import { reasonText, sharpeText } from '../../../src/pages/sweeps/isItRealText'
import { SWEEP } from './fixtures'

const REASONS = [
  ['trial_left_out', 'a trial was left out'],
  ['objective_unknown', 'the objective is unknown for a trial'],
  ['constant_series', 'a trial, half or path earned the same non-zero amount every session'],
  ['too_few_sessions', 'too few sessions'],
  ['too_few_trials', 'too few trials'],
  ['too_many_splits', 'too many splits for the sessions'],
  ['no_sharpe_error', "the Sharpe ratio's error could not be estimated"],
  ['sharpe_not_positive', 'the Sharpe ratio is not positive'],
  ['no_in_sample_spread', 'the in-sample results do not differ'],
  ['off_the_grid', 'the best trial is off the parameter grid'],
  ['no_neighbours', 'the best trial has no neighbours'],
  ['groups_not_even', 'the number of groups is not even, so they cannot be halved'],
  ['groups_above_sessions', 'fewer sessions than the groups they are split into'],
  ['ragged_series', 'the trials do not share their sessions'],
  ['no_p_value', 'the trials have no usable p-values'],
  ['carries_positions', 'the daily series cannot purge a position held across a group edge, so a strategy that carries positions has no paths'],
] as const

const CPCV = 'CPCV out-of-sample paths'
const CPCV_LINE = 'instead of one out-of-sample result, CPCV gives a spread of them'

function family<T>(value: T) {
  return { trials_total: 42, trials_left_out: 0, value, unknown: null }
}

function own<T>(value: T) {
  return { trials_total: 6, trials_left_out: 0, value, unknown: null }
}

const H = { p_value: 0.012, sharpe: 0.1, haircut: 0.25 }
const PATHS = { paths: 5, groups: 6, median: 0.1, spread: 0.05, below_zero: 0.2 }

function scope(patch: Partial<ValidationScope> = {}): ValidationScope {
  return {
    window: null,
    trials_total: 6,
    trials_left_out: 0,
    family_trials: 42,
    family_left_out: 0,
    flat_trials: 0,
    sessions: 120,
    sessions_left_out: 0,
    sessions_per_year: 100,
    best: { trial_index: 2, objective_value: 90000 },
    adjusted_p_values: family([
      { trial_index: 2, t: 3.1, p_value: 0.001, holm: 0.006, benjamini_hochberg: 0.004, benjamini_yekutieli: 0.009 },
    ]),
    deflated_sharpe: family({
      probability: 0.962,
      threshold: 0.95,
      sharpe: 0.1,
      benchmark: 0.05,
      trials: 42,
      effective_trials: 11.5,
      average_correlation: 0.31,
      sharpe_variance: 0.00012,
      skew: -0.2,
      kurtosis: 3.4,
    }),
    backtest_length: family({ years: 2.4, years_available: 1.1, annual_sharpe: 1.5, effective_trials: 11.5 }),
    haircut: family({ t: 3.1, p_value: 0.001, bonferroni: H, holm: H, bhy: H }),
    t_hurdle: own({ t: 3.1, hurdle: 3 }),
    pbo: own({ pbo: 0.5, threshold: 0.05, groups: 10, combinations: 252 }),
    degradation: own({ slope: -0.4, intercept: 5000, in_sample_mean: 90000, out_of_sample_mean: 20000 }),
    out_of_sample_loss: own(0.31),
    cpcv_paths: own(PATHS),
    plateau: own({ value: 90000, neighbours: 3, possible: 4, median: 70000, median_ratio: null, positive_share: 0.75, worst: -1000 }),
    ...patch,
  }
}

function validated(scopes: ValidationScope[]): Validation {
  return { sharpe_basis: 'pnl_no_risk_free_deduction', objective: 'net_pnl', scopes }
}

function show(validation: Validation | null, patch: Partial<Sweep> = {}) {
  render(<IsItReal sweep={{ ...SWEEP, validation, ...patch } as unknown as Sweep} />)
  return within(screen.getByRole('region', { name: 'Is it real' }))
}

function row(page: ReturnType<typeof show>, name: string) {
  const found = page.getByRole('cell', { name }).closest('tr')
  if (!found) {
    throw new Error(`no row for ${name}`)
  }
  return within(found)
    .getAllByRole('cell')
    .map((cell) => cell.textContent)
}

describe('a sweep with no figures says why', () => {
  it('for a sweep that finished before they were kept', () => {
    const page = show(null)
    expect(page.getByText('This sweep finished before these figures were kept, so it has none.')).toBeInTheDocument()
    expect(page.queryByRole('table')).not.toBeInTheDocument()
  })

  it('for a sweep still running', () => {
    expect(show(null, { status: 'running' }).getByText('These figures come when the sweep is done.')).toBeInTheDocument()
  })

  it('for a sweep that stopped', () => {
    expect(show(null, { status: 'failed' }).getByText('This sweep did not finish, so it has none of these figures.')).toBeInTheDocument()
  })

  it('and treats a list row, with no field at all, the same way', () => {
    render(<IsItReal sweep={SWEEP as unknown as Sweep} />)
    expect(screen.getByText('This sweep finished before these figures were kept, so it has none.')).toBeInTheDocument()
  })
})

describe('the figures', () => {
  it('shows the number beside its threshold, and never a verdict', () => {
    const page = show(validated([scope()]))
    const deflated = row(page, 'Deflated Sharpe ratio')
    expect(deflated.slice(1, 3)).toEqual(['0.962', 'threshold 0.95'])
    expect(row(page, 't-statistic hurdle').slice(1, 3)).toEqual(['t 3.10', 'hurdle 3.0'])
    expect(row(page, 'Probability of backtest overfitting').slice(1, 3)).toEqual(['0.500', 'threshold 0.05'])
    expect(screen.getByRole('region', { name: 'Is it real' }).textContent).not.toMatch(/pass|fail|✓|✔/i)
  })

  it('says what a PBO of 0.5 means', () => {
    expect(row(show(validated([scope()])), 'Probability of backtest overfitting')[3]).toContain('0.5 means no better than random')
  })

  it('annualises the daily Sharpe ratios by the square root of the sessions a year', () => {
    const page = show(validated([scope()]))
    expect(sharpeText(0.1, 100)).toBe('1.000 a year')
    expect(row(page, 'Deflated Sharpe ratio')[3]).toContain('Sharpe 1.000 a year, benchmark 0.500 a year')
    expect(row(page, 'Sharpe haircut')[3]).toContain('Bonferroni: p 0.0120, Sharpe 1.000 a year, haircut 0.250')
  })

  it('shows the daily figure, labelled, when the sessions a year are unknown', () => {
    const page = show(validated([scope({ sessions_per_year: null })]))
    expect(row(page, 'Deflated Sharpe ratio')[3]).toContain('Sharpe 0.100 daily, benchmark 0.050 daily')
    expect(row(page, 'Sharpe haircut')[3]).toContain('Holm: p 0.0120, Sharpe 0.100 daily')
    expect(page.getByText(/sessions a year unknown/)).toBeInTheDocument()
  })

  it('writes the sessions a year to one place, for the server works them out', () => {
    const page = show(validated([scope({ sessions_per_year: 247.33333333333334 })]))
    expect(page.getByText(/; 247\.3 sessions a year$/)).toBeInTheDocument()
  })

  it('leaves the annual Sharpe of the backtest length as it is', () => {
    const page = show(validated([scope()]))
    expect(row(page, 'Minimum backtest length').slice(1, 4)).toEqual([
      '2.40 years needed',
      '1.10 years available',
      'annual Sharpe 1.500, 11.5 effective trials',
    ])
  })

  it("shows each figure's own trial count: the family's or the sweep's", () => {
    const page = show(validated([scope()]))
    for (const name of ['Deflated Sharpe ratio', 'Minimum backtest length', 'Sharpe haircut']) {
      expect(row(page, name)[4]).toBe('42 trials of the family')
    }
    for (const name of ['t-statistic hurdle', 'Probability of backtest overfitting', 'Performance degradation', 'Probability of out-of-sample loss', CPCV, 'Plateau around the best trial']) {
      expect(row(page, name)[4]).toBe('6 trials of this sweep')
    }
  })

  it('names the trials left out, only when there are any', () => {
    const left = { ...own({ t: 3.1, hurdle: 3 }), trials_left_out: 2 }
    const page = show(validated([scope({ t_hurdle: left })]))
    expect(row(page, 't-statistic hurdle')[4]).toBe('6 trials of this sweep, 2 left out')
    expect(row(page, 'Sharpe haircut')[4]).not.toContain('left out')
  })

  it("formats what is in the objective's unit, money at the edge", () => {
    const page = show(validated([scope()]))
    expect(page.getByText('Best trial: 2, ₹900.00')).toBeInTheDocument()
    expect(row(page, 'Plateau around the best trial')[1]).toBe('₹900.00')
    expect(row(page, 'Performance degradation')[3]).toContain('in-sample mean ₹900.00, out-of-sample mean ₹200.00')
  })

  it('labels a number whose unit it cannot read, and never calls it money', () => {
    const page = show(validated([scope()]), { best_trial: null })
    expect(page.getByText("Best trial: 2, 90000 in the objective's unit")).toBeInTheDocument()
  })

  it('says unknown for a ratio the plateau does not have, and for no best trial', () => {
    const page = show(validated([scope({ best: null })]))
    expect(row(page, 'Plateau around the best trial')[3]).toContain('median ratio unknown')
    expect(page.getByText('Best trial: unknown')).toBeInTheDocument()
  })

  it('states the basis of its Sharpe ratios', () => {
    expect(show(validated([scope()])).getByText('Sharpe ratios here are of the P&L, with no risk-free rate deducted.')).toBeInTheDocument()
  })

  it('lists the adjusted p-values of each trial', () => {
    const table = show(validated([scope()])).getByRole('table', { name: 'Adjusted p-values, This sweep' })
    expect(within(table).getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['2', '3.10', '0.0010', '0.0060', '0.0040', '0.0090'])
  })
})

describe('a figure the server could not work out', () => {
  it.each(REASONS)('reads as unknown with its reason: %s', (reason, words) => {
    expect(reasonText(reason)).toBe(`unknown: ${words}`)
  })

  it('says so in the table, with its trial count and nothing invented', () => {
    const unknown = { trials_total: 6, trials_left_out: 1, value: null, unknown: 'too_few_sessions' }
    const page = show(validated([scope({ pbo: unknown })]))
    expect(row(page, 'Probability of backtest overfitting').slice(1)).toEqual([
      'unknown: too few sessions',
      '',
      '',
      '6 trials of this sweep, 1 left out',
    ])
  })

  it('tells a sweep of too few sessions for its groups what it reads on PBO', () => {
    const unknown = { trials_total: 6, trials_left_out: 0, value: null, unknown: 'groups_above_sessions' }
    const page = show(validated([scope({ pbo: unknown })]))
    expect(row(page, 'Probability of backtest overfitting')[1]).toBe('unknown: fewer sessions than the groups they are split into')
  })

  it('keeps a reason it has no words for, rather than hiding it', () => {
    expect(reasonText('a_new_reason')).toBe('unknown: a_new_reason')
    expect(reasonText(null)).toBe('unknown')
  })

  it('says why the adjusted p-values are missing', () => {
    const unknown = { trials_total: 42, trials_left_out: 0, value: null, unknown: 'trial_left_out' }
    expect(show(validated([scope({ adjusted_p_values: unknown })])).getByText(/Adjusted p-values: unknown: a trial was left out/)).toBeInTheDocument()
  })
})

describe("CPCV's paths", () => {
  it('shows the median and the spread a year, the share below zero and what they came from', () => {
    const page = show(validated([scope()]))
    expect(row(page, CPCV).slice(1, 3)).toEqual(['median Sharpe 1.000 a year', ''])
    expect(row(page, CPCV)[3]).toBe(`spread 0.500 a year, 0.200 of paths below zero, 5 paths from 6 groups; ${CPCV_LINE}`)
  })

  it('labels the median and the spread daily when the sessions a year are unknown', () => {
    const page = show(validated([scope({ sessions_per_year: null })]))
    expect(row(page, CPCV)[1]).toBe('median Sharpe 0.100 daily')
    expect(row(page, CPCV)[3]).toContain('spread 0.050 daily')
  })

  it('says unknown for the spread of one path, and counts one path as one', () => {
    const page = show(validated([scope({ cpcv_paths: own({ ...PATHS, paths: 1, spread: null, below_zero: 0 }) })]))
    expect(row(page, CPCV)[1]).toBe('median Sharpe 1.000 a year')
    expect(row(page, CPCV)[3]).toContain('spread unknown, 0.000 of paths below zero, 1 path from 6 groups')
  })

  it("shows its own trial count, not the scope's", () => {
    const page = show(validated([scope({ cpcv_paths: { ...own(PATHS), trials_total: 4, trials_left_out: 1 } })]))
    expect(row(page, CPCV)[4]).toBe('4 trials of this sweep, 1 left out')
  })

  it('reads as unknown with its reason, invents no number and still says what it is', () => {
    const unknown = { trials_total: 6, trials_left_out: 0, value: null, unknown: 'carries_positions' }
    const page = show(validated([scope({ cpcv_paths: unknown })]))
    expect(row(page, CPCV).slice(1)).toEqual([
      'unknown: the daily series cannot purge a position held across a group edge, so a strategy that carries positions has no paths',
      '',
      CPCV_LINE,
      '6 trials of this sweep',
    ])
  })

  it('shows one set of paths per window of a walk-forward', () => {
    const later = scope({ window: 1, cpcv_paths: own({ ...PATHS, median: 0.2 }) })
    const page = show(validated([scope({ window: 0 }), later]), { kind: 'walk_forward' })
    expect(row(within(page.getByRole('region', { name: 'Window 0' })), CPCV)[1]).toBe('median Sharpe 1.000 a year')
    expect(row(within(page.getByRole('region', { name: 'Window 1' })), CPCV)[1]).toBe('median Sharpe 2.000 a year')
  })

  it('says a sweep kept before this figure has none, and shows the rest', () => {
    const page = show(validated([scope({ cpcv_paths: undefined })]))
    expect(row(page, CPCV).slice(1)).toEqual(['unknown: this sweep finished before this figure was kept', '', CPCV_LINE, ''])
    expect(row(page, 'Deflated Sharpe ratio')[1]).toBe('0.962')
  })
})

describe('a strategy that carries a position (VAL-9)', () => {
  const PBO = 'Probability of backtest overfitting'
  const PBO_DETAIL = '10 groups, 252 combinations; 0.5 means no better than random'
  const DEGRADATION = 'Performance degradation'
  const LOSS = 'Probability of out-of-sample loss'
  const UNPURGED = 'unpurged: this strategy carries positions, and the daily series can drop whole sessions but never one trade'

  it('keeps PBO and marks it unpurged, with its number unchanged', () => {
    const page = show(validated([scope({ carries_positions: true })]))
    expect(row(page, PBO).slice(1, 3)).toEqual(['0.500', 'threshold 0.05'])
    expect(row(page, PBO)[3]).toBe(`${PBO_DETAIL}; ${UNPURGED}`)
  })

  it('marks the figures read from the same combinations', () => {
    const page = show(validated([scope({ carries_positions: true })]))
    expect(row(page, DEGRADATION)[3]).toContain(UNPURGED)
    expect(row(page, LOSS).slice(1, 4)).toEqual(['0.310', '', UNPURGED])
  })

  it('marks no figure that does not read them', () => {
    const page = show(validated([scope({ carries_positions: true })]))
    for (const name of ['Deflated Sharpe ratio', 'Plateau around the best trial', CPCV]) {
      expect(row(page, name)[3]).not.toContain(UNPURGED)
    }
  })

  it('puts no note beside a PBO it could not work out', () => {
    const pbo = { trials_total: 6, trials_left_out: 0, value: null, unknown: 'too_few_trials' }
    const page = show(validated([scope({ carries_positions: true, pbo })]))
    expect(row(page, PBO).slice(1, 4)).toEqual(['unknown: too few trials', '', ''])
  })

  it('shows no note for an intraday strategy', () => {
    const page = show(validated([scope({ carries_positions: false })]))
    expect(row(page, PBO)[3]).toBe(PBO_DETAIL)
    expect(page.queryByText(/purged/)).not.toBeInTheDocument()
  })

  it('claims nothing either way for a sweep kept before it said', () => {
    const page = show(validated([scope({ carries_positions: undefined })]))
    expect(row(page, PBO)[3]).toBe(PBO_DETAIL)
    expect(page.queryByText(/purged/)).not.toBeInTheDocument()
  })
})

describe('flat trials (VAL-5)', () => {
  it('says how many of the family never traded, only when some did not', () => {
    expect(show(validated([scope({ flat_trials: 3 })])).getByText('3 flat trials counted as Sharpe 0')).toBeInTheDocument()
  })

  it('says nothing of them when there are none', () => {
    expect(show(validated([scope()])).queryByText(/flat trial/)).not.toBeInTheDocument()
  })

  it('shows what a flat family cannot have as unknown', () => {
    const value = {
      probability: 0.5,
      threshold: 0.95,
      sharpe: 0,
      benchmark: 0,
      trials: 42,
      effective_trials: 11.5,
      average_correlation: null,
      sharpe_variance: 0.00012,
      skew: null,
      kurtosis: null,
    }
    const detail = row(show(validated([scope({ deflated_sharpe: family(value) })])), 'Deflated Sharpe ratio')[3]
    expect(detail).toContain('average correlation unknown')
    expect(detail).toContain('skew unknown')
    expect(detail).toContain('kurtosis unknown')
  })

  it('reads a flat best trial as Sharpe 0 and t 0, its haircut and length unknown', () => {
    const notPositive = { trials_total: 42, trials_left_out: 0, value: null, unknown: 'sharpe_not_positive' }
    const flat = scope({
      deflated_sharpe: family({ ...(scope().deflated_sharpe.value as NonNullable<ValidationScope['deflated_sharpe']['value']>), sharpe: 0 }),
      t_hurdle: own({ t: 0, hurdle: 3 }),
      haircut: notPositive,
      backtest_length: notPositive,
    })
    const page = show(validated([flat]))
    expect(row(page, 'Deflated Sharpe ratio')[3]).toContain('Sharpe 0.000 a year')
    expect(row(page, 't-statistic hurdle')[1]).toBe('t 0.00')
    expect(row(page, 'Sharpe haircut')[1]).toBe('unknown: the Sharpe ratio is not positive')
    expect(row(page, 'Minimum backtest length')[1]).toBe('unknown: the Sharpe ratio is not positive')
  })
})

describe('a walk-forward', () => {
  it('shows one scope per window', () => {
    const page = show(validated([scope({ window: 0 }), scope({ window: 1, trials_total: 3 })]), { kind: 'walk_forward' })
    expect(page.getByRole('region', { name: 'Window 0' })).toBeInTheDocument()
    const second = within(page.getByRole('region', { name: 'Window 1' }))
    expect(second.getByText(/^3 trials; /)).toBeInTheDocument()
    expect(page.queryByRole('region', { name: 'This sweep' })).not.toBeInTheDocument()
  })
})
