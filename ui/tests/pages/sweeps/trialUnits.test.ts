import { describe, expect, it } from 'vitest'
import type { Trial } from '../../../src/api/types/sweeps'
import { sortedTrials } from '../../../src/pages/sweeps/TrialTable'

function trial(index: number, winRate: number, counted?: 'legs' | 'positions'): Trial {
  return {
    trial_index: index,
    parameters: {},
    metrics: { labels: [], win_rate: { value: winRate, n: 10, unit: 'ratio' } } as unknown as Trial['metrics'],
    run_id: `r${index}`,
    is_oos: null,
    window: null,
    trades_counted: counted,
  }
}

describe('a sweep whose trials were counted two ways', () => {
  it('ranks a trade figure within each unit, positions first, never one against the other', () => {
    const trials = [trial(0, 0.9), trial(1, 0.4, 'positions'), trial(2, 0.6, 'positions'), trial(3, 0.7, 'legs')]
    const ranked = sortedTrials(trials, 'metric:win_rate', 'highest first').map((each) => each.trial_index)
    expect(ranked).toEqual([2, 1, 0, 3])
  })

  it('ranks a figure of the days across every trial', () => {
    const trials = [trial(0, 0.9), trial(1, 0.4, 'positions')].map((each, place) => ({
      ...each,
      metrics: { labels: [], net_pnl: { value: place === 0 ? 50 : 10, n: 5, unit: 'paise' } } as unknown as Trial['metrics'],
    }))
    const ranked = sortedTrials(trials, 'metric:net_pnl', 'highest first').map((each) => each.trial_index)
    expect(ranked).toEqual([0, 1])
  })
})
