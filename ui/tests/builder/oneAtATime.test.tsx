import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { type Draft, bound, parameter, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument, readDocument } from '../../src/builder/fromDocument'
import { openLeg, open, preview, type } from './form'

const WHY = 'One position at a time chooses every open itself, so a leg has no re-entry or lazy leg of its own.'

function alone(patch: Partial<Draft> = {}): Draft {
  return { ...straddle(), oneAtATime: true, oneMaxEntries: '10', ...patch }
}

describe('one position at a time', () => {
  it('saves its pick and its max entries and loads them back', () => {
    const saved = toDocument(alone())
    expect(saved.one_at_a_time).toEqual({ pick: 'highest_premium', max_entries: 10 })
    expect(fromDocument(saved)).toMatchObject({ oneAtATime: true, onePick: 'highest_premium', oneMaxEntries: '10' })
    expect(toDocument(fromDocument(saved))).toEqual(saved)
    expect(readDocument(saved).unread).toEqual([])
  })

  it('saves no key when it is off, reads a stored null as off and keeps a parameter for its cap', () => {
    const off = toDocument(straddle())
    expect(off).not.toHaveProperty('one_at_a_time')
    expect(fromDocument({ ...off, one_at_a_time: null }).oneAtATime).toBe(false)
    expect(readDocument({ ...off, one_at_a_time: null }).unread).toEqual([])
    const capped = alone({ parameters: [{ ...parameter(), name: 'most', value: '3' }], oneMaxEntries: bound('most') })
    expect(toDocument(capped).one_at_a_time).toEqual({ pick: 'highest_premium', max_entries: { param: 'most' } })
    expect(fromDocument(toDocument(capped)).oneMaxEntries).toBe(bound('most'))
  })

  it('switches on under the entry, writes the field and disables each leg’s re-entry and the lazy legs, saying why', async () => {
    await open()
    const entry = within(screen.getByRole('group', { name: 'Entry' }))
    const first = await openLeg('Leg 1')
    expect(entry.queryByLabelText('Max entries')).toBeNull()
    expect(first.getByLabelText('Re-entry')).toBeEnabled()
    expect(screen.getByRole('button', { name: 'Add a lazy leg' })).toBeEnabled()
    await userEvent.click(entry.getByLabelText('One position at a time'))
    await type(entry.getByLabelText('Max entries'), '10')
    expect(preview().one_at_a_time).toEqual({ pick: 'highest_premium', max_entries: 10 })
    expect(first.getByLabelText('Re-entry')).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Add a lazy leg' })).toBeDisabled()
    expect(screen.getAllByText(WHY).length).toBeGreaterThan(0)
    await userEvent.click(entry.getByLabelText('One position at a time'))
    expect(preview()).not.toHaveProperty('one_at_a_time')
    expect(first.getByLabelText('Re-entry')).toBeEnabled()
    expect(screen.queryByText(WHY)).toBeNull()
  })
})
