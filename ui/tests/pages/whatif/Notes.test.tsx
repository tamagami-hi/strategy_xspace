import { screen } from '@testing-library/react'
import { beforeEach, expect, it, vi } from 'vitest'
import { LINK, THE_OFFER, THE_SETTING, begun, visit } from './desk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))

beforeEach(() => localStorage.clear())

it('puts each note of the offer on the charts it is about', async () => {
  const left = THE_SETTING.days_left
  await begun(
    visit(LINK, {}, {
      ...THE_OFFER,
      notes: [
        { about: 'paths', days_left: null, words: 'on the paths' },
        { about: 'straddle', days_left: [left], words: 'on the straddle' },
        { about: 'straddle', days_left: [left + 1], words: 'of another day' },
      ],
    }),
  )
  expect(screen.getByRole('img', { name: 'Drawn: NIFTY spot' })).toHaveTextContent('on the paths')
  expect(screen.getByRole('img', { name: 'Drawn: NIFTY ATM straddle' })).toHaveTextContent('on the straddle')
  expect(screen.queryByText('of another day')).not.toBeInTheDocument()
})
