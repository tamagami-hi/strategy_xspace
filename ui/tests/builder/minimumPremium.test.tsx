import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { type Draft, type LegDraft, bound, leg, parameter, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument, readDocument } from '../../src/builder/fromDocument'
import { legWords } from '../../src/builder/plainLeg'
import { open, preview, type } from './form'

const RULES: Partial<LegDraft>[] = [
  { strike: 'ATM' },
  { strike: 'premium_gte', premiumRupees: '50' },
  { strike: 'straddle_width', widthMultiplier: '0.5', widthDirection: 'down' },
  { strike: 'closest_delta', delta: '0.3' },
  { strike: 'delta_range', deltaFrom: '0.2', deltaTo: '0.4' },
  { strike: 'exact', strikeRupees: '25000' },
  { strike: 'chain', chainMode: 'offset', offset: '2', pickedOn: '2026-10-30T09:20:00' },
]

function strikeOf(draft: Draft) {
  return toDocument(draft).legs[0].strike as Record<string, unknown>
}

function withLeg(patch: Partial<LegDraft>): Draft {
  return { ...straddle(), legs: [{ ...leg('a', 'PE'), ...patch }] }
}

describe('a leg’s minimum premium', () => {
  it.each(RULES)('saves ₹30 as 3000 paise inside the strike and loads it back, under %o', (rule) => {
    const draft = withLeg({ ...rule, floorKind: 'rupees', floorRupees: '30' })
    const saved = toDocument(draft)
    expect(strikeOf(draft).min_premium_paise).toBe(3000)
    const loaded = fromDocument(saved)
    expect(loaded.legs[0]).toMatchObject({ floorKind: 'rupees', floorRupees: '30' })
    expect(toDocument(loaded)).toEqual(saved)
    expect(readDocument(saved).unread).toEqual([])
  })

  it.each(RULES)('saves None as no key at all and loads it back as None, under %o', (rule) => {
    const saved = toDocument(withLeg(rule))
    expect(strikeOf(withLeg(rule))).not.toHaveProperty('min_premium_paise')
    expect(fromDocument(saved).legs[0]).toMatchObject({ floorKind: 'none', floorRupees: '' })
  })

  it('reads a stored null as None and keeps a parameter, a fraction of a rupee and a blank amount', () => {
    const saved = toDocument(withLeg({ strike: 'closest_delta', delta: '0.3' }))
    const stored = { ...saved, legs: [{ ...saved.legs[0], strike: { ...strikeOf(fromDocument(saved)), min_premium_paise: null } }] }
    expect(fromDocument(stored).legs[0].floorKind).toBe('none')
    expect(readDocument(stored).unread).toEqual([])
    const named = { ...straddle(), parameters: [{ ...parameter(), name: 'floor', value: '3000' }] }
    const withParameter: Draft = { ...named, legs: [{ ...leg('a', 'CE'), floorKind: 'rupees', floorRupees: bound('floor') }] }
    expect(strikeOf(withParameter).min_premium_paise).toEqual({ param: 'floor' })
    expect(fromDocument(toDocument(withParameter)).legs[0].floorRupees).toBe(bound('floor'))
    expect(strikeOf(withLeg({ floorKind: 'rupees', floorRupees: '30.5' })).min_premium_paise).toBe(3050)
    expect(strikeOf(withLeg({ floorKind: 'rupees', floorRupees: '' })).min_premium_paise).toBe('')
  })

  it('says the leg waits under its floor in the plain words, and nothing when None', () => {
    const floored = { ...leg('a', 'PE'), strike: 'closest_delta' as const, delta: '0.3', floorKind: 'rupees' as const, floorRupees: '30' }
    expect(legWords(floored)).toBe('sell 1 lot PE of delta closest to 0.3, waiting while it is priced under ₹30')
    expect(legWords({ ...floored, floorKind: 'none' })).toBe('sell 1 lot PE of delta closest to 0.3')
  })

  it('offers None or ₹ on an option leg under any strike rule and shows the amount only for ₹', async () => {
    await open()
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    const choice = () => first.getByLabelText('Minimum premium')
    expect((choice() as HTMLSelectElement).value).toBe('none')
    expect(within(choice()).getAllByRole('option').map((each) => each.textContent)).toEqual(['None', '₹'])
    expect(first.queryByLabelText('Minimum premium, ₹')).toBeNull()
    for (const rule of ['ATM', 'premium_gte', 'closest_delta', 'exact']) {
      await userEvent.selectOptions(first.getByLabelText('Strike'), rule)
      expect(choice()).toBeTruthy()
    }
    await userEvent.selectOptions(choice(), 'rupees')
    await type(first.getByLabelText('Minimum premium, ₹'), '30')
    expect(preview().legs[0].strike).toEqual({ type: 'exact_strike', strike_paise: null, min_premium_paise: 3000 })
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'closest_delta')
    await type(first.getByLabelText('Delta'), '0.3')
    expect(preview().legs[0].strike).toEqual({ type: 'closest_delta', target: 0.3, min_premium_paise: 3000 })
    await userEvent.selectOptions(choice(), 'none')
    expect(first.queryByLabelText('Minimum premium, ₹')).toBeNull()
    expect(preview().legs[0].strike).toEqual({ type: 'closest_delta', target: 0.3 })
  })
})
