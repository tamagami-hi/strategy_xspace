import { describe, expect, it } from 'vitest'
import type { LegRulesAsked } from '../../src/api/types/book'
import { EMPTY_DRAFT, askedOf, draftOf, stepUnits, withStopUnit } from '../../src/simulator/legRules'
import { activityOf } from '../../src/simulator/activity'
import { READINGS_WHY, actedWords, closeWords, distanceWords, trailWords } from '../../src/simulator/legWords'
import { at } from '../replay/fixtures'
import { bookOf, leg } from './page'

const RULES: LegRulesAsked = {
  risk: {
    stop_loss: { type: 'underlying', value_paise: 5_000 },
    target: { type: 'delta', value: 0.6 },
    trailing: { x: { type: 'underlying', value_paise: 2_000 }, y: { type: 'underlying', value_paise: 1_000 } },
    timed_trailing: { start_after: '5m' },
    lock_and_trail: null,
    check_on: { type: 'ltp' },
  },
  reentry: { on: 'stop_loss', type: 're_cost', max_count: 2 },
}

describe('a leg rules draft', () => {
  it('sends each unit as the builder reads it: % as a number, points and the underlying in paise, delta as a number', () => {
    const typed = { ...EMPTY_DRAFT, stopUnit: 'points' as const, stop: '12.50', targetUnit: 'pct' as const, target: '40' }
    expect(askedOf(typed)).toEqual({
      value: {
        risk: {
          stop_loss: { type: 'points', value_paise: 1_250 },
          target: { type: 'pct', value: 40 },
          trailing: null,
          timed_trailing: null,
          lock_and_trail: null,
          check_on: { type: 'ltp' },
        },
        reentry: null,
      },
    })
  })

  it('reads saved rules back into the form and sends them unchanged', () => {
    expect(askedOf(draftOf(RULES))).toEqual({ value: RULES })
  })

  it('offers delta for stop and target only, and trails a stop only in its own unit', () => {
    expect(stepUnits('underlying').map(([unit]) => unit)).toEqual(['none', 'underlying'])
    expect(stepUnits('pct').map(([unit]) => unit)).toEqual(['none', 'pct', 'points'])
    expect(stepUnits('none').map(([unit]) => unit)).toEqual(['none'])
    expect(stepUnits('delta')).toEqual([])
    const trailed = { ...draftOf(RULES), lockAt: '20', lockProfit: '5', trailEvery: '10', trailBy: '5' }
    const delta = withStopUnit(trailed, 'delta')
    expect([delta.trailX, delta.trailY, delta.trailAfter, delta.lockAt]).toEqual(['', '', '', ''])
    expect(withStopUnit(draftOf(RULES), 'points').trailUnit).toBe('pct')
  })

  it('starts with None in each dropdown, and None sends no stop, target or trail', () => {
    expect([EMPTY_DRAFT.stopUnit, EMPTY_DRAFT.targetUnit, EMPTY_DRAFT.trailUnit]).toEqual(['none', 'none', 'none'])
    const asked = askedOf({ ...EMPTY_DRAFT, stop: '25', target: '40', trailX: '10', trailY: '5' })
    expect(asked).toEqual({ value: { risk: { stop_loss: null, target: null, trailing: null, timed_trailing: null, lock_and_trail: null, check_on: { type: 'ltp' } }, reentry: null } })
    const none = draftOf({ ...RULES, risk: { ...RULES.risk, target: null, trailing: null } })
    expect([none.targetUnit, none.trailUnit]).toEqual(['none', 'none'])
  })

  it('asks for an amount once a unit is chosen, and a stop to trail', () => {
    const problem = (patch: Partial<typeof EMPTY_DRAFT>) => ('problem' in askedOf({ ...EMPTY_DRAFT, ...patch }) ? askedOf({ ...EMPTY_DRAFT, ...patch }) : null)
    expect(problem({ stopUnit: 'pct' })).toEqual({ problem: 'Enter the stop, or choose None.' })
    expect(problem({ targetUnit: 'points' })).toEqual({ problem: 'Enter the target, or choose None.' })
    expect(problem({ stopUnit: 'pct', stop: '25', trailUnit: 'pct' })).toEqual({ problem: 'Trailing takes both steps, each above 0.' })
    expect(withStopUnit({ ...draftOf(RULES) }, 'none').trailUnit).toBe('none')
    expect(withStopUnit({ ...EMPTY_DRAFT }, 'pct').trailUnit).toBe('none')
  })

  it('refuses a delta outside 0 to 1, a half-filled lock, or re-entries without a count', () => {
    const problem = (patch: Partial<typeof EMPTY_DRAFT>) => 'problem' in askedOf({ ...EMPTY_DRAFT, ...patch })
    expect(problem({ stopUnit: 'delta', stop: '1.2' })).toBe(true)
    expect(problem({ stopUnit: 'delta', stop: '0' })).toBe(true)
    expect(problem({ stopUnit: 'delta', stop: '1' })).toBe(false)
    expect(problem({ lockAt: '20' })).toBe(true)
    expect(problem({ reentryOn: 'target', reentryMost: '' })).toBe(true)
    expect(problem({ trailAfter: '5 minutes' })).toBe(true)
  })
})

describe('the words of a leg’s trail', () => {
  it('names the trailing step, when it starts and the lock, or says there is none', () => {
    expect(trailWords(RULES.risk)).toBe('Trail: each underlying ₹20.00 in its favour moves the stop underlying ₹10.00, from 5m after entry')
    const pct = { ...RULES.risk, trailing: { x: { type: 'pct' as const, value: 10 }, y: { type: 'pct' as const, value: 5 } }, timed_trailing: null }
    expect(trailWords(pct)).toBe('Trail: each 10% of premium in its favour moves the stop 5% of premium')
    const locked = { ...pct, trailing: null, lock_and_trail: { lock_at_paise: 100_000, lock_profit_paise: 50_000, trail_every_paise: 20_000, trail_by_paise: 10_000 } }
    expect(trailWords(locked)).toBe('Trail: once the premium is ₹1,000.00 in its favour the stop keeps ₹500.00 a unit, then ₹100.00 more for each further ₹200.00')
    expect(trailWords({ ...RULES.risk, trailing: null, timed_trailing: null })).toBe('No trail')
  })
})

describe('the two readings of a candle day', () => {
  it('names the minute each reading was hit, or says it was not', () => {
    const at = Date.UTC(2026, 10, 3, 5, 12)
    expect(actedWords({ acted_ts: at, close_ts: null })).toBe('High/low, worst first: hit at 10:42')
    expect(closeWords({ acted_ts: at, close_ts: null })).toBe('Close: not hit')
    expect(closeWords({ acted_ts: at, close_ts: at })).toBe('Close: hit at 10:42')
    expect(READINGS_WHY).toContain('the close shows what a close-only rule would have done')
  })

  it('gives a distance in the unit chosen', () => {
    expect(distanceWords('pct', 12_500, 10_000, 10_000)).toBe('25.00% of premium away')
    expect(distanceWords('points', 12_500, 10_000, 10_000)).toBe('₹25.00 away')
    expect(distanceWords('delta', 12_500, 10_000, 10_000)).toBe(null)
    expect(distanceWords('points', null, 10_000, 10_000)).toBe(null)
  })
})

describe('the activity of a leg its rules exited and re-entered', () => {
  it('names the rule that exited and the leg a re-entry came from', () => {
    const stopped = leg({ exits: [{ ts: at(120), lots: 1, quantity: 65, price_paise: 12_800, realised_paise: -170_000, reason: 'stop' }] })
    const again = leg({ id: 2, entry_ts: at(180), made_by: { leg: 1, reentry: 1 } })
    const texts = activityOf(bookOf(150, [stopped, again]), 'NIFTY').map((row) => row.text)
    expect(texts[1]).toMatch(/, by its stop$/)
    expect(texts[2]).toMatch(/, re-entry 1 of leg 1$/)
  })
})
