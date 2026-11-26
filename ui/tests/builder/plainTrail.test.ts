import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, leg, straddle } from '../../src/builder/draft'
import { legTrailSentence, overallTrailSentence } from '../../src/builder/plainTrail'

const PER_UNIT = ' (per unit; × lot size × lots for rupees).'
const LOCK: Partial<LegDraft> = { lockAt: '20', lockProfit: '5', trailEvery: '10', trailBy: '5' }
const STEPS: Partial<LegDraft> = { trailXKind: 'points', trailX: '10', trailYKind: 'points', trailY: '5' }
const OVERALL_LOCK: Partial<Draft> = { overallLockAt: '2000', overallLockProfit: '500', overallTrailEvery: '500', overallTrailBy: '250' }

function sold(patch: Partial<LegDraft>) {
  return { ...leg('a', 'CE'), ...patch }
}

function bought(patch: Partial<LegDraft>) {
  return { ...leg('a', 'CE'), action: 'buy' as const, ...patch }
}

describe("a leg's moved stop in one sentence, on its side and in its own numbers", () => {
  it('says nothing while the stop does not move', () => {
    expect(legTrailSentence(sold({}), 'none')).toBeNull()
  })

  it('says a sold leg locks once the premium is below entry, per unit', () => {
    expect(legTrailSentence(sold(LOCK), 'lock')).toBe(
      `Sold: once the premium is ₹20 below entry, the stop moves to keep ₹5 a unit, then ₹5 more for every further ₹10${PER_UNIT}`,
    )
  })

  it('says a bought leg locks once the premium is above entry', () => {
    expect(legTrailSentence(bought(LOCK), 'lock')).toBe(
      `Bought: once the premium is ₹20 above entry, the stop moves to keep ₹5 a unit, then ₹5 more for every further ₹10${PER_UNIT}`,
    )
  })

  it('says the steps of a sold leg lower the stop and of a bought leg raise it', () => {
    expect(legTrailSentence(sold(STEPS), 'steps')).toBe(`Sold: each time the premium falls a further ₹10, the stop moves ₹5 lower${PER_UNIT}`)
    expect(legTrailSentence(bought(STEPS), 'steps')).toBe(`Bought: each time the premium rises a further ₹10, the stop moves ₹5 higher${PER_UNIT}`)
  })

  it('says steps in % of the entry price with no rupees to multiply', () => {
    const pct = bought({ trailXKind: 'pct', trailX: '10', trailYKind: 'pct', trailY: '5' })
    expect(legTrailSentence(pct, 'steps')).toBe(
      'Bought: each time the premium rises a further 10% of the entry price, the stop moves 5% of the entry price higher.',
    )
  })

  it('says each step in its own unit when a stored document mixes them', () => {
    const mixed = sold({ trailXKind: 'pct', trailX: '10', trailYKind: 'points', trailY: '5' })
    expect(legTrailSentence(mixed, 'steps')).toBe(`Sold: each time the premium falls a further 10% of the entry price, the stop moves ₹5 lower${PER_UNIT}`)
  })

  it('says both, the tighter stop winning, and from when they start', () => {
    expect(legTrailSentence(sold({ ...STEPS, ...LOCK, timedAfter: '30m' }), 'both')).toBe(
      'Sold, from 30m after entry: each time the premium falls a further ₹10, the stop moves ₹5 lower; ' +
        `once the premium is ₹20 below entry, the stop moves to keep ₹5 a unit, then ₹5 more for every further ₹10; the tighter stop wins${PER_UNIT}`,
    )
  })

  it('shows a blank amount as a gap and a parameter by its name, with rupees grouped the Indian way', () => {
    expect(legTrailSentence(sold({ lockAt: '1250.5', lockProfit: '=kept' }), 'lock')).toBe(
      `Sold: once the premium is ₹1,250.5 below entry, the stop moves to keep parameter kept a unit, then ₹… more for every further ₹…${PER_UNIT}`,
    )
  })
})

describe("the strategy's moved stop in one sentence, in rupees of MTM", () => {
  it('says nothing while the overall stop does not move', () => {
    expect(overallTrailSentence(straddle(), 'none')).toBeNull()
  })

  it('says the lock in rupees of the whole strategy', () => {
    expect(overallTrailSentence({ ...straddle(), ...OVERALL_LOCK }, 'lock')).toBe(
      'When the strategy is ₹2,000 in profit, the stop moves to keep ₹500, then ₹250 more for every further ₹500.',
    )
  })

  it('says the steps, and both with the tighter stop winning', () => {
    const steps = { ...straddle(), overallTrailX: '1000', overallTrailY: '500' }
    expect(overallTrailSentence(steps, 'steps')).toBe('For every ₹1,000 of profit the strategy reaches, the overall stop moves ₹500 up.')
    expect(overallTrailSentence({ ...steps, ...OVERALL_LOCK }, 'both')).toBe(
      'For every ₹1,000 of profit the strategy reaches, the overall stop moves ₹500 up; ' +
        'when the strategy is ₹2,000 in profit, the stop moves to keep ₹500, then ₹250 more for every further ₹500; the tighter stop wins.',
    )
  })
})
