import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { figureLine, figureTitle } from '../../src/results/analysisLabels'

const WORKER = join(process.cwd(), '..', 'tests', 'python', 'ssp_worker', 'test_supervisor.py')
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
