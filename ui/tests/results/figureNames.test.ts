import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { ITEM_LABELS, figureLine, figureTitle } from '../../src/results/analysisLabels'
import { tableTitle } from '../../src/results/tableLabels'

const WORKER = join(process.cwd(), '..', 'tests', 'python', 'ssp_worker', 'complete_summary.py')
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
})

describe('a stored report from before the rank table was dropped', () => {
  it('still names its rank table, figure and items', () => {
    expect(figureTitle('options_rank_buckets')).toBe('P&L by volatility rank')
    expect(figureLine('options_rank_buckets')).not.toBeNull()
    expect(tableTitle('options_rank_buckets')).toBe('P&L by volatility rank')
    expect(ITEM_LABELS['options.pnl_by_vix_rank']).toBeDefined()
    expect(ITEM_LABELS['options.pnl_by_atm_iv_rank']).toBeDefined()
  })
})

describe('the volatility-targeted equity', () => {
  it('says the size is capped at twice the run and rounded to whole lots', () => {
    expect(figureLine('conditioning_target')).toContain('capped at twice the run')
    expect(figureLine('conditioning_target')).toContain('whole lots')
  })
})
