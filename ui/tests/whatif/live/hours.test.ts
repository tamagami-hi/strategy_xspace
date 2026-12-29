import { describe, expect, it } from 'vitest'
import type { LiveStatus } from '../../../src/api/types/live'
import { nextTurn, whyShut } from '../../../src/whatif/live/hours'
import { CLOSED, FROM_THE_FILE, LIVE, NO_SESSION, OFF, STOPPED, WAITING, at } from './statuses'

const EARLY = 'Live data opens at 09:15.'
const OVER = 'The market closed at 15:30. Live data is shut for today.'

describe('the hours of live data', () => {
  it.each([
    ['live', LIVE],
    ['read from the file', FROM_THE_FILE],
    ['waited for', WAITING],
    ['stopped', STOPPED],
  ])('are the session of the day while live data is %s: from its first moment to its last, and no other', (_, status) => {
    const clocks = ['00:10', '09:14:59', '09:15', '12:00', '15:29:59', '15:30', '23:59']
    expect(clocks.map((clock) => whyShut(status, at(clock)))).toEqual([EARLY, EARLY, null, null, null, OVER, OVER])
  })

  it('are not there when live data is off, on a day without a session and once the server has closed', () => {
    const said = (status: LiveStatus) => whyShut(status, at('12:00'))
    expect([OFF, NO_SESSION, CLOSED].map(said)).toEqual(['Live data is off.', 'The exchange is shut today, so there is no live data.', OVER])
  })

  it('are unknown and so shut while the server does not name them', () => {
    const unknown = { ...WAITING, waiting_for: null, expected_ts: null }
    expect(whyShut({ ...unknown, opens_ts: null }, at('12:00'))).toBe('Waiting for live data.')
    expect(whyShut({ ...unknown, closes_ts: null }, at('12:00'))).toBe('Waiting for live data.')
  })

  it('turn at the opening and at the close', () => {
    expect(['09:00', '09:15', '15:29', '15:30'].map((clock) => nextTurn(LIVE, at(clock)))).toEqual([at('09:15'), at('15:30'), at('15:30'), null])
    expect(nextTurn(NO_SESSION, at('09:00'))).toBeNull()
  })
})
