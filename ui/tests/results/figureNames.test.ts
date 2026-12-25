import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { GROUP_ORDER, ITEM_LABELS, figureLine, figureTitle } from '../../src/results/analysisLabels'
import { FIGURES } from '../../src/results/figureLabels'
import { tableTitle } from '../../src/results/tableLabels'

const WORKER = join(process.cwd(), '..', 'tests', 'python', 'ssp_worker', 'complete_summary.py')
const ATTRIBUTION = join(process.cwd(), '..', 'python', 'ssp_worker', 'analyses', 'attribution.py')
const UNEXPLAINED = /\b(P&L|MAE|MFE|DTE|IV|CUSUM|ACF|PACF|theta|gamma|vega|delta|bootstrap|resampled|permutation|drawdown|underwater|regime|turbulent|in sample|out of sample|percentile rank|bps)\b|π/i
const RULE_REGIMES = ['gap', 'realised_vol_tercile', 'trend', 'vix_bucket']

function drawnByAFullSuite() {
  const block = /"figures": \[([^\]]*)\]/.exec(readFileSync(WORKER, 'utf8'))?.[1] ?? ''
  return [...block.matchAll(/"([a-z_]+)"/g)].map(([, name]) => name)
}

describe("a worker figure's card", () => {
  it('has a name and a line for every figure of a full suite and of every rule regime', () => {
    const names = [...new Set([...drawnByAFullSuite(), ...RULE_REGIMES.map((regime) => `conditional_${regime}`)])]
    expect(names.length).toBeGreaterThan(15)
    expect(names.filter((name) => figureTitle(name) === name || figureLine(name) === null)).toEqual([])
  })

  it('has a name and a line for each chart of what was held', () => {
    const [, block] = /HELD_PARTS = \{([\s\S]*?)\n\}/.exec(readFileSync(ATTRIBUTION, 'utf8')) ?? []
    const names = [...(block ?? '').matchAll(/f"\{HELD\}(_[a-z]+)"/g)].map(([, part]) => `attribution_held${part}`)
    expect(names).toHaveLength(4)
    expect(names.filter((name) => figureTitle(name) === name || figureLine(name) === null)).toEqual([])
  })

  it('says of a moving line that it is drawn over each run of days, not over the last ones', () => {
    const moving = ['stability_rolling', 'stability_sharpe', 'edge_stability_sharpe', 'edge_stability_calmar']
    for (const name of moving) {
      expect(`${figureTitle(name)} ${figureLine(name)}`).not.toMatch(/lately|the last \d+/)
    }
    expect(figureTitle('stability_rolling')).toBe('The average day over each 20 days')
    expect(figureTitle('edge_stability_sharpe')).toBe('The Sharpe ratio over each 20 and 60 days')
    expect(figureTitle('edge_stability_calmar')).toBe('The Calmar ratio over each 20 and 60 days')
    expect(figureLine('edge_stability_positions')).toContain('over the 20 trading days up to each day')
  })

  it('says the days since the results last shifted, on the chart, its table and its number', () => {
    expect(figureTitle('breaks_run_length')).toBe('Days since the results last shifted')
    expect(tableTitle('breaks_bocpd')).toBe('Days since the results last shifted, day by day')
    expect(ITEM_LABELS['breaks.bocpd.pnl']).toBe('Days since the results last shifted (Bayesian)')
    expect(ITEM_LABELS['breaks.bocpd.underlying']).toBe('Days since the index last shifted (Bayesian)')
  })

  it('names what was held by the underlying, since a stock run draws it too', () => {
    for (const name of ['attribution_held_delta', 'attribution_held_gamma']) {
      expect(figureLine(name)).toContain('the underlying')
      expect(figureLine(name)).not.toContain('index')
    }
  })

  it('never has the name of the group it stands in, so a heading is one thing', () => {
    expect(Object.keys(FIGURES).filter((name) => GROUP_ORDER.includes(figureTitle(name)))).toEqual([])
  })

  it('is named in plain words, with no code, Greek letter or statistician’s word left alone', () => {
    const words = Object.keys(FIGURES).flatMap((name) => [figureTitle(name), figureLine(name) ?? '']).concat(Object.values(ITEM_LABELS), GROUP_ORDER)
    expect(words.filter((text) => UNEXPLAINED.test(text.replace(/\([^)]*\)/g, '')))).toEqual([])
  })
})

describe('a stored report from before the rank table was dropped', () => {
  it('still names its rank table, figure and items', () => {
    expect(figureTitle('options_rank_buckets')).toBe('By how high volatility stood')
    expect(figureLine('options_rank_buckets')).not.toBeNull()
    expect(tableTitle('options_rank_buckets')).toBe('Net profit by how high volatility stood')
    expect(ITEM_LABELS['options.pnl_by_vix_rank']).toBeDefined()
    expect(ITEM_LABELS['options.pnl_by_atm_iv_rank']).toBeDefined()
  })
})

describe('the volatility-targeted equity', () => {
  it('says the size is capped at twice the run and rounded to whole lots', () => {
    expect(figureLine('conditioning_target')).toContain('at most twice as many')
    expect(figureLine('conditioning_target')).toContain('whole lots')
  })
})
