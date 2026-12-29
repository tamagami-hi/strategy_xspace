import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, expect, it, vi } from 'vitest'
import { LINK, THE_OFFER, THE_SETTING, begun, visit } from './desk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))

beforeEach(() => localStorage.clear())

it.each([
  [0, String(THE_SETTING.closes_ts - 30 * 60_000)],
  [1, 'the close'],
])('ends the closest paths of the at-the-money straddle early on an expiry day alone: %i days left', async (left, until) => {
  await begun(visit(LINK, { 'PUT /api/v1/replays/r1/what-if': () => Response.json({ ...THE_SETTING, days_left: left }) }))
  const endOf = (name: string) => screen.getByRole('img', { name: `Drawn: ${name}` }).dataset.closestUntil
  expect([endOf('NIFTY ATM straddle'), endOf('NIFTY spot')]).toEqual([until, 'the close'])
})

it('puts each note of the offer into Basis, under the names of the charts it is about, and none on a chart', async () => {
  const left = THE_SETTING.days_left
  await begun(
    visit(LINK, {}, {
      ...THE_OFFER,
      notes: [
        { about: 'paths', days_left: null, words: 'on the paths' },
        { about: 'straddle', days_left: [left], words: 'on the straddle' },
        { about: 'straddle', days_left: [left + 1], words: 'of another day' },
        { about: 'far_options', days_left: null, words: 'on far options' },
      ],
    }),
  )
  expect(screen.queryByText(/on the paths|on the straddle/)).not.toBeInTheDocument()
  await userEvent.click(screen.getByRole('tab', { name: 'Basis' }))
  const under = (name: string) =>
    within(screen.getByRole('region', { name }))
      .getAllByRole('paragraph')
      .map((each) => each.textContent)
  expect(under('NIFTY spot')).toEqual(['on the paths'])
  expect(under('NIFTY ATM straddle')).toEqual([expect.stringMatching(/^Each path changes to the strike at its own money/), 'on the straddle'])
  expect(under('NIFTY ATM IV')).toEqual([expect.stringMatching(/^No path is drawn for a volatility/)])
  expect(under('Notes laid on this server')).toEqual(['Options 1.5% from the money or further: on far options'])
  expect(screen.queryByText('of another day')).not.toBeInTheDocument()
})
