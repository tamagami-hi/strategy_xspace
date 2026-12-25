import { describe, expect, it } from 'vitest'
import { figureLine } from '../../src/results/analysisLabels'

describe('a regime card', () => {
  it.each(['regimes_markov_equity', 'regimes_hmm_equity'])('%s says its days are read from the days before, not smoothed', (name) => {
    expect(figureLine(name)).toMatch(/expected for each day from the days before it, not smoothed \(.*Markov model\)\.$/)
  })

  it.each(['regimes_markov_probability', 'regimes_hmm_probability'])('%s says what it is the chance of', (name) => {
    expect(figureLine(name)).toMatch(/^The chance each day of a wild market, from the days before it/)
  })
})
