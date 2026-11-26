import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, leg, straddle, toDocument } from '../../src/builder/draft'
import { pathWords } from '../../src/builder/plainPath'
import { legMode, legModePatch, legProblems, overallMode, overallModePatch, overallProblems } from '../../src/builder/trail'

const LOCK: Partial<LegDraft> = { lockAt: '20', lockProfit: '5', trailEvery: '10', trailBy: '5' }
const STEPS: Partial<LegDraft> = { trailXKind: 'points', trailX: '10', trailYKind: 'points', trailY: '5' }

function withLeg(patch: Partial<LegDraft>) {
  return { ...leg('a', 'CE'), ...patch }
}

function messages(each: LegDraft, mode = legMode(each)) {
  return legProblems(each, mode).map((problem) => problem.message)
}

function fields(each: LegDraft, mode = legMode(each)) {
  return legProblems(each, mode).flatMap((problem) => problem.fields)
}

describe("a leg's choice of how its stop moves", () => {
  it('reads the choice from what the leg holds', () => {
    expect(legMode(withLeg({}))).toBe('none')
    expect(legMode(withLeg(STEPS))).toBe('steps')
    expect(legMode(withLeg(LOCK))).toBe('lock')
    expect(legMode(withLeg({ ...STEPS, ...LOCK }))).toBe('both')
  })

  it('turns the steps on in the unit last chosen, and clears what a choice hides', () => {
    expect(legModePatch(withLeg({ trailYKind: 'points' }), 'steps')).toMatchObject({ trailXKind: 'points', lockAt: '', trailBy: '' })
    expect(legModePatch(withLeg({ ...STEPS, ...LOCK }), 'lock')).toEqual({ trailXKind: 'none', trailX: '', trailY: '' })
    expect(legModePatch(withLeg({ ...STEPS, ...LOCK, timedAfter: '5m' }), 'none')).toEqual({
      trailXKind: 'none',
      trailX: '',
      trailY: '',
      lockAt: '',
      lockProfit: '',
      trailEvery: '',
      trailBy: '',
      timedAfter: '',
    })
    expect(legModePatch(withLeg(STEPS), 'both')).toEqual({ trailXKind: 'points' })
  })

  it('writes no start delay that nothing follows', () => {
    const hidden = { ...straddle(), legs: [withLeg({ timedAfter: '30m' })] }
    expect(toDocument(hidden).legs[0].risk.timed_trailing).toBeNull()
    const shown = { ...straddle(), legs: [withLeg({ ...LOCK, timedAfter: '30m' })] }
    expect(toDocument(shown).legs[0].risk.timed_trailing).toEqual({ start_after: '30m' })
  })
})

describe("the checks on a leg's moved stop, before it is saved", () => {
  it('finds nothing wrong in a whole lock and whole steps on a leg with a stop', () => {
    expect(messages(withLeg({ ...STEPS, ...LOCK, timedAfter: '90s' }))).toEqual([])
  })

  it('asks for a stop-loss before steps can move it, and marks the choice', () => {
    const bare = withLeg({ ...STEPS, stopKind: 'none', stopValue: '' })
    expect(messages(bare)).toEqual(['Steps move the stop-loss; set a stop-loss first.'])
    expect(fields(bare)).toEqual(['mode'])
    expect(messages(withLeg({ ...LOCK, stopKind: 'none', stopValue: '' }))).toEqual([])
  })

  it('asks for both step amounts, each above 0', () => {
    expect(messages(withLeg({ trailXKind: 'pct', trailYKind: 'pct' }))).toEqual(['Fill in both amounts of the steps.'])
    expect(fields(withLeg({ trailXKind: 'pct', trailYKind: 'pct' }))).toEqual(['x', 'y'])
    expect(messages(withLeg({ ...STEPS, trailX: '0', trailY: 'five' }))).toEqual([
      "The premium's move must be above 0.",
      "The stop's move must be a number, such as 20 or 20.5.",
    ])
  })

  it('asks for all four lock amounts, once chosen, marking each that is missing', () => {
    expect(messages(withLeg({}), 'lock')).toEqual(['Fill in all four amounts to lock a profit.'])
    expect(fields(withLeg({ lockAt: '20' }))).toEqual(['profit', 'every', 'by'])
  })

  it('takes a kept profit of 0 but no other amount of 0, and no kept profit above the one that starts the lock', () => {
    expect(messages(withLeg({ ...LOCK, lockProfit: '0' }))).toEqual([])
    expect(messages(withLeg({ ...LOCK, lockAt: '0', lockProfit: '0', trailEvery: '-1', trailBy: '0' }))).toEqual([
      'The profit that starts the lock must be above 0.',
      'The further profit must be above 0.',
      'The extra profit kept must be above 0.',
    ])
    expect(messages(withLeg({ ...LOCK, lockProfit: '-1' }))).toEqual(['The profit kept must be 0 or more.'])
    const over = withLeg({ ...LOCK, lockProfit: '25' })
    expect(messages(over)).toEqual(["The profit kept can't be more than the profit that starts the lock."])
    expect(fields(over)).toEqual(['profit'])
  })

  it('leaves a parameter to the server', () => {
    expect(messages(withLeg({ ...LOCK, lockAt: '=at', lockProfit: '=kept' }))).toEqual([])
    expect(messages(withLeg({ ...STEPS, trailX: '=step' }))).toEqual([])
    expect(messages(withLeg({ ...LOCK, timedAfter: '=delay' }))).toEqual([])
  })

  it('takes a start delay as a whole number of seconds, minutes or hours', () => {
    expect(messages(withLeg({ ...LOCK, timedAfter: '30 minutes' }))).toEqual(['Start only after takes a whole number and s, m or h: 90s, 5m or 2h.'])
    expect(fields(withLeg({ ...LOCK, timedAfter: '1.5h' }))).toEqual(['after'])
    expect(messages(withLeg({ ...LOCK, timedAfter: '2h' }))).toEqual([])
  })
})

describe("the strategy's moved stop", () => {
  const LOCKED: Partial<Draft> = { overallLockAt: '2000', overallLockProfit: '500', overallTrailEvery: '500', overallTrailBy: '250' }

  it('reads the choice from what the strategy holds and clears what a choice hides', () => {
    expect(overallMode(straddle())).toBe('none')
    expect(overallMode({ ...straddle(), overallTrailX: '1000' })).toBe('steps')
    expect(overallMode({ ...straddle(), ...LOCKED })).toBe('lock')
    expect(overallMode({ ...straddle(), ...LOCKED, overallTrailY: '500' })).toBe('both')
    expect(overallModePatch('lock')).toEqual({ overallTrailX: '', overallTrailY: '' })
    expect(overallModePatch('steps')).toEqual({ overallLockAt: '', overallLockProfit: '', overallTrailEvery: '', overallTrailBy: '' })
    expect(overallModePatch('both')).toEqual({})
  })

  it('asks for an overall stop before steps can move it, and checks the lock as a leg does', () => {
    const bare = { ...straddle(), overallStopKind: 'none' as const, overallTrailX: '1000', overallTrailY: '500' }
    expect(overallProblems(bare).map((each) => each.message)).toEqual(['Steps move the overall stop-loss; set an overall stop-loss first.'])
    const over = { ...straddle(), ...LOCKED, overallLockProfit: '3000' }
    expect(overallProblems(over).map((each) => each.message)).toEqual(["The profit kept can't be more than the profit that starts the lock."])
    expect(overallProblems(straddle(), 'steps').map((each) => each.message)).toEqual(['Fill in both amounts of the steps.'])
  })

  it("refuses an amount of 0 where the engine's reader does, and takes a kept profit equal to the one that starts the lock", () => {
    const zeros = { ...straddle(), overallLockAt: '0', overallLockProfit: '0', overallTrailEvery: '0', overallTrailBy: '0' }
    expect(overallProblems(zeros, 'lock').map((each) => each.message)).toEqual([
      'The profit that starts the lock must be above 0.',
      'The further profit must be above 0.',
      'The extra profit kept must be above 0.',
    ])
    expect(overallProblems({ ...straddle(), ...LOCKED, overallLockProfit: '2000' })).toEqual([])
    expect(messages(withLeg({ ...LOCK, lockProfit: '20' }))).toEqual([])
  })
})

describe('a refused path named in words', () => {
  it.each([
    ['/legs/0/risk/lock_and_trail/lock_profit_paise', 'Leg 1, the lock, the profit kept'],
    ['/legs/1/lots', 'Leg 2, lots'],
    ['/lazy_legs/0/risk/trailing', 'Lazy leg 1, the steps'],
    ['/legs/0/risk/timed_trailing', 'Leg 1, start only after'],
    ['/overall_risk/trailing/x_paise', 'Overall risk, the steps, the move that counts a step'],
    ['/overall_risk/lock_and_trail/lock_at_paise', 'Overall risk, the lock, the profit that starts it'],
    ['/timing/entry', 'Timing, entry'],
    ['/exit_conditions/0/expr', 'Exit condition 1, expression'],
    ['/parameters/sl_pct/value', 'Parameter sl_pct, value'],
    ['/filters/excluded_dates/2', 'Filters, excluded dates 3'],
  ])('names %s as %s', (path, words) => {
    expect(pathWords(path)).toBe(words)
  })

  it('names a problem of no path as the document', () => {
    expect(pathWords(undefined)).toBe('The document')
    expect(pathWords('')).toBe('The document')
  })
})
