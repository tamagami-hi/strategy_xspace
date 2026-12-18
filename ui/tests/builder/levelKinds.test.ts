import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, leg, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument, readDocument } from '../../src/builder/fromDocument'
import { legHolds } from '../../src/builder/plainLeg'
import { legTrailSentence } from '../../src/builder/plainTrail'
import { inPlainWords } from '../../src/builder/plainWords'

const DELTA: Partial<LegDraft> = {
  strike: 'closest_delta',
  delta: '0.25',
  stopKind: 'delta',
  stopValue: '0.5',
  targetKind: 'delta',
  targetValue: '0.05',
}
const UNDERLYING: Partial<LegDraft> = { stopKind: 'underlying', stopValue: '50', targetKind: 'underlying', targetValue: '120.5' }
const UNDERLYING_STEPS: Partial<LegDraft> = {
  ...UNDERLYING,
  trailXKind: 'underlying',
  trailX: '20',
  trailYKind: 'underlying',
  trailY: '10',
  timedAfter: '5m',
}
const LOCK: Partial<LegDraft> = { lockAt: '20', lockProfit: '5', trailEvery: '10', trailBy: '5' }

function withLeg(patch: Partial<LegDraft>): Draft {
  return { ...straddle(), legs: [{ ...leg('a', 'CE'), ...patch }] }
}

function riskOf(patch: Partial<LegDraft>) {
  return toDocument(withLeg(patch)).legs[0].risk
}

describe("a leg's stop and target on delta or on the underlying (SPEC-37)", () => {
  it('saves a delta level as a number and an underlying level and its steps in paise', () => {
    expect(riskOf(DELTA)).toMatchObject({
      stop_loss: { type: 'delta', value: 0.5 },
      target: { type: 'delta', value: 0.05 },
      trailing: null,
      timed_trailing: null,
      lock_and_trail: null,
    })
    expect(riskOf(UNDERLYING_STEPS)).toMatchObject({
      stop_loss: { type: 'underlying', value_paise: 5000 },
      target: { type: 'underlying', value_paise: 12050 },
      trailing: { x: { type: 'underlying', value_paise: 2000 }, y: { type: 'underlying', value_paise: 1000 } },
      timed_trailing: { start_after: '5m' },
    })
  })

  it.each([DELTA, UNDERLYING, UNDERLYING_STEPS, { ...UNDERLYING, ...LOCK }, { stopKind: 'delta', stopValue: '=d', targetKind: 'pct', targetValue: '50' }])(
    'reads back what it saved, whole: %o',
    (patch) => {
      const draft = withLeg(patch as Partial<LegDraft>)
      const written = toDocument(draft)
      expect(fromDocument(written)).toEqual(draft)
      expect(readDocument(written).unread).toEqual([])
    },
  )

  it('opens a stored version with delta stops and targets whole, as it was saved', () => {
    const stored = toDocument(straddle())
    const legs = stored.legs.map((each) => ({
      ...each,
      strike: { type: 'closest_delta', target: 0.25 },
      risk: { ...each.risk, stop_loss: { type: 'delta', value: 0.5 }, target: { type: 'delta', value: 0.05 } },
    }))
    const read = readDocument({ ...stored, legs })
    expect(read.unread).toEqual([])
    expect(read.draft.legs.map((each) => [each.stopKind, each.stopValue, each.targetKind, each.targetValue])).toEqual([
      ['delta', '0.5', 'delta', '0.05'],
      ['delta', '0.5', 'delta', '0.05'],
    ])
  })

  it('leaves a version on the premium exactly as it was, every earlier level and step among them', () => {
    const earlier: Partial<LegDraft>[] = [
      {},
      { stopKind: 'points', stopValue: '20.5', targetKind: 'premium', targetValue: '150' },
      { stopKind: 'expr', stopValue: 'atr(bar(spot, "5m"), 14)', targetKind: 'pct', targetValue: '50' },
      { trailXKind: 'pct', trailX: '10', trailYKind: 'points', trailY: '5', timedAfter: '30m', ...LOCK },
    ]
    for (const patch of earlier) {
      const written = toDocument(withLeg(patch))
      expect(toDocument(fromDocument(written))).toEqual(written)
      expect(readDocument(written).unread).toEqual([])
    }
    expect(riskOf({}).stop_loss).toEqual({ type: 'pct', value: 25 })
    expect(riskOf({ trailXKind: 'pct', trailX: '10', trailYKind: 'points', trailY: '5' }).trailing).toEqual({
      x: { type: 'pct', value: 10 },
      y: { type: 'points', value_paise: 500 },
    })
  })
})

describe('the plain words of a delta and an underlying level', () => {
  it('names a delta stop and target by their delta', () => {
    expect(legHolds({ ...leg('a', 'CE'), ...DELTA })).toBe('a stop at delta 0.5 and a target at delta 0.05')
  })

  it('names an underlying stop against the leg and its target in its favour', () => {
    expect(legHolds({ ...leg('a', 'CE'), ...UNDERLYING })).toBe(
      'a stop on a ₹50 move of the underlying against it and a target on a ₹120.5 move of the underlying in its favour',
    )
  })

  it('names the steps of an underlying stop in underlying points', () => {
    expect(legHolds({ ...leg('a', 'CE'), ...UNDERLYING_STEPS })).toContain('a stop trailing ₹10 for every ₹20 move of the underlying')
    expect(legTrailSentence({ ...leg('a', 'CE'), ...UNDERLYING_STEPS }, 'steps')).toBe(
      "Sold, from 5m after entry: each time the underlying moves a further ₹20 in the leg's favour, the stop on the underlying moves ₹10 closer.",
    )
  })

  it("says the operator's delta strategy whole", () => {
    const draft: Draft = { ...straddle(), legs: [{ ...leg('ce', 'CE'), ...DELTA }, { ...leg('pe', 'PE'), ...DELTA }] }
    expect(inPlainWords(draft).join(' ')).toContain('A stop at delta 0.5 and a target at delta 0.05 on each leg')
  })
})
