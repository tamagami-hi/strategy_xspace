import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createRef } from 'react'
import { describe, expect, it, vi } from 'vitest'
import type { Explained } from '../../../src/api/types/whatifEvents'
import type { PictureAnswer } from '../../../src/api/types/whatif'
import { Announcements } from '../../../src/whatif/events/Announcements'
import { BUDGET, ELECTION, ELEVEN, GAP, RBI, RBI_WITHOUT_A_MINUTE, TEN, at, pictureAt } from './cases'

const START = at(9, 45)
const WORDS =
  '10:00: the RBI announces its decision now. On 8 earlier RBI days the index went 0.5% away within the next 15 minutes, the middle one, and 1.1% at the furthest, either way.'

function open(explained: readonly Explained[], first = START) {
  const onExplain = vi.fn()
  const page = (position: number, picture: PictureAnswer | null) => (
    <Announcements picture={picture} position={position} after={createRef()} onExplain={onExplain} />
  )
  const view = render(page(first, pictureAt(first, explained)))
  return { onExplain, to: (position: number, picture: PictureAnswer | null = pictureAt(position, explained)) => view.rerender(page(position, picture)) }
}

function notice() {
  return screen.queryByRole('status')?.textContent ?? null
}

describe('the notice of an announcement', () => {
  it('stands from its minute on, once, and goes 15 minutes of the day later', () => {
    const { to } = open([RBI])
    expect(notice()).toBeNull()
    to(TEN - 1000)
    expect(notice()).toBeNull()
    to(TEN)
    expect(notice()).toBe(WORDS)
    expect(screen.getAllByRole('status')).toHaveLength(1)
    to(at(10, 14))
    expect(notice()).toBe(WORDS)
    to(at(10, 15))
    expect(notice()).toBeNull()
  })

  it('names the Budget speech', () => {
    const { to } = open([BUDGET])
    to(ELEVEN)
    expect(notice()).toMatch(/^11:00: the Budget speech begins now\. On 5 earlier Budget days the index went 0\.6% away/)
  })

  it('can be closed, stays away, and comes back when the clock is set before its minute', async () => {
    const { to } = open([RBI])
    to(TEN)
    await userEvent.click(screen.getByRole('button', { name: 'Hide the notice of 10:00' }))
    expect(notice()).toBeNull()
    to(at(10, 5))
    expect(notice()).toBeNull()
    to(at(10, 20))
    to(at(10, 5))
    expect(notice()).toBeNull()
    to(at(9, 50))
    expect(notice()).toBeNull()
    to(at(10, 2))
    expect(notice()).toBe(WORDS)
  })

  it('comes back after a step back without having been closed', () => {
    const { to } = open([RBI])
    to(at(10, 30))
    expect(notice()).toBeNull()
    to(at(9, 59))
    to(TEN)
    expect(notice()).toBe(WORDS)
  })

  it('is not there for a clock that never passed the minute', () => {
    const { to } = open([RBI], at(10, 5))
    expect(notice()).toBeNull()
    to(at(10, 6))
    expect(notice()).toBeNull()
    to(at(9, 55))
    to(TEN)
    expect(notice()).toBe(WORDS)
  })

  it('stands on while no picture is there', () => {
    const { to } = open([RBI])
    to(TEN, null)
    expect(notice()).toBe(WORDS)
  })

  it.each([
    [{ earlier: { days: 0, not_read: 2, without_a_minute: 0 }, quarter_hour: { days: 0, middle_percent: null, furthest_percent: null } }, '10:00: the RBI announces its decision now. No earlier RBI day is held.'],
    [{ quarter_hour: { days: 0, middle_percent: null, furthest_percent: null } }, '10:00: the RBI announces its decision now. On no earlier RBI day can the next 15 minutes be counted.'],
    [{ quarter_hour: null }, '10:00: the RBI announces its decision now. On no earlier RBI day can the next 15 minutes be counted.'],
    [{ quarter_hour: { days: 2, middle_percent: null, furthest_percent: 1.1 } }, '10:00: the RBI announces its decision now. On 2 earlier RBI days the index went 1.1% away at the furthest within the next 15 minutes, either way.'],
    [{ quarter_hour: { days: 1, middle_percent: null, furthest_percent: 1.1 } }, '10:00: the RBI announces its decision now. On 1 earlier RBI day the index went 1.1% away at the furthest within the next 15 minutes, either way.'],
  ])('shows no middle one of fewer than three days: %#', (changed, words) => {
    const { to } = open([{ ...RBI, ...changed }])
    to(TEN)
    expect(notice()).toBe(words)
  })

  it('stands for no other kind, and for no minute that is not entered', () => {
    const { to } = open([{ ...ELECTION, at_ts: TEN }, { ...GAP, at_ts: TEN }, RBI_WITHOUT_A_MINUTE])
    to(TEN)
    to(at(10, 5))
    expect(notice()).toBeNull()
  })

  it('carries the button that opens its block', async () => {
    const { to, onExplain } = open([RBI])
    to(TEN)
    await userEvent.click(screen.getByRole('button', { name: 'What stands behind it' }))
    expect(onExplain).toHaveBeenCalledExactlyOnceWith('policy')
  })
})
