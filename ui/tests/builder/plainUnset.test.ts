import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, leg, straddle } from '../../src/builder/draft'
import { inPlainWords } from '../../src/builder/plainWords'

const BLANK_LEG: Partial<LegDraft> = {
  lots: '',
  stopKind: 'points',
  stopValue: '',
  trailXKind: 'points',
  trailX: '',
  trailYKind: 'points',
  trailY: '',
  lockAt: '',
  lockProfit: '5',
  trailEvery: '',
  trailBy: '',
  momentum: 'pct_up',
  momentumValue: '',
}

function words(patch: Partial<Draft>, legPatch: Partial<LegDraft>) {
  return inPlainWords({ ...straddle(), ...patch, legs: [{ ...leg('a', 'CE'), ...legPatch }] }).join(' ')
}

describe('an amount left blank in plain words', () => {
  it('reads as its unit with a gap, never as "an unset value" in the middle of a sentence', () => {
    const text = words({ overallTrailX: '', overallTrailY: '500', overallStopKind: 'mtm', overallStop: '' }, BLANK_LEG)
    expect(text).not.toContain('unset value')
    expect(text).toContain('a stop trailing ₹… a unit for every ₹… move')
    expect(text).toContain('a per-unit lock of ₹5 at ₹…, then ₹… for every ₹…')
    expect(text).toContain('waits for its premium to rise …%')
    expect(text).toContain('… lots')
    expect(text).toContain('the overall stop trails ₹500 for every ₹…')
  })

  it('reads a trail in % of the entry with its percent gap', () => {
    const text = words({}, { trailXKind: 'pct', trailX: '', trailYKind: 'pct', trailY: '4' })
    expect(text).toContain('a stop trailing 4% for every …% move')
  })
})
