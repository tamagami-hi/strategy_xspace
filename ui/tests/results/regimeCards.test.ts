import { describe, expect, it } from 'vitest'
import { figureLine } from '../../src/results/analysisLabels'

describe('a regime card', () => {
  it.each(['regimes_markov_equity', 'regimes_hmm_equity'])('%s says its days are predicted, not smoothed', (name) => {
    expect(figureLine(name)).toMatch(/predicted .*, not smoothed\.$/)
  })

  it.each(['regimes_markov_probability', 'regimes_hmm_probability'])('%s says whose probability it predicts', (name) => {
    expect(figureLine(name)).toBe('The predicted probability of the turbulent regime, day by day.')
  })
})
