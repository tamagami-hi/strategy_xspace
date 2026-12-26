import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { TimeAlone, WhatIfSetting } from '../../src/api/types/whatif'
import { TimeTakes } from '../../src/whatif/TimeTakes'
import { OFFER, SETTING } from './answers'
import { CLOSE, EXPIRY_DAY_TIME, MINUTE, NEXT_MORNING, ON_EXPIRY, THREE, TIME } from './timeAnswers'

const RUPEES = /-?₹[\d,]+\.\d\d/g

function shown(time: TimeAlone, setting: WhatIfSetting = SETTING, lot: number | null = 50) {
  render(<TimeTakes time={time} lot={lot} offer={OFFER} setting={setting} />)
  return screen.getByRole('region', { name: 'What time alone takes' })
}

function rows() {
  return within(screen.getByRole('list', { name: 'What goes, and by when' })).getAllByRole('listitem')
}

function paiseIn(text: string) {
  return [...text.matchAll(RUPEES)].map(([rupees]) => Math.round(Number(rupees.replace(/[₹,]/g, '')) * 100))
}

describe('what time alone takes', () => {
  it('splits the price into worth now and time value, which add up as they are shown', () => {
    shown(TIME)
    const [price, worth, value] = paiseIn(screen.getByText(/^₹64\.60 is/).textContent ?? '')
    expect([price, worth, value]).toEqual([6460, 1200, 5260])
    expect(worth + value).toBe(price)
  })

  it("holds today's close, tomorrow's 09:20 and the expiry with a day left", () => {
    shown(TIME)
    expect(rows().map((row) => within(row).getByRole('heading').textContent)).toEqual([
      'By 15:15',
      "By today's close, 15:30",
      'By 09:20 on 16 March',
      'By the expiry, 15:30 on 16 March',
    ])
  })

  it("holds neither today's close nor another morning on an expiry day", () => {
    shown(EXPIRY_DAY_TIME, ON_EXPIRY)
    expect(rows().map((row) => within(row).getByRole('heading').textContent)).toEqual(['By 15:15', 'By the expiry, 15:30 today'])
  })

  it('offers no time past the expiry, whatever the answer holds', () => {
    const takes = [...EXPIRY_DAY_TIME.takes, { by: 'next_morning', by_ts: NEXT_MORNING, paise: 5260 } as const]
    shown({ ...EXPIRY_DAY_TIME, takes }, ON_EXPIRY)
    expect(rows()).toHaveLength(2)
    expect(screen.queryByText(/09:20/)).not.toBeInTheDocument()
  })

  it('says each part in rupees, for a lot and as a share of the time value', () => {
    shown(TIME)
    const [quarter, close, , expiry] = rows()
    expect(quarter).toHaveTextContent('₹1.25')
    expect(quarter).toHaveTextContent('₹62.50 for a lot of 50, 2.4% of the time value')
    expect(close).toHaveTextContent('₹125.00 for a lot of 50, 4.8% of the time value')
    expect(expiry).toHaveTextContent('₹2,630.00 for a lot of 50, the whole time value')
  })

  it('says that the lot is unknown and shows the rest', () => {
    shown(TIME, SETTING, null)
    expect(rows()[0]).toHaveTextContent('lot size unknown, 2.4% of the time value')
  })

  it('puts the move that makes it good beside every figure, and a reason where there is none', () => {
    shown(TIME)
    for (const row of rows()) {
      expect(row).toHaveTextContent(/Made good by [\d,.]+ points down; no move up does it/)
    }
    expect(rows()[0]).toHaveTextContent('Made good by 2.55 points down')
  })

  it('names both moves where both exist, and says when a move is not worked out', () => {
    shown({ ...EXPIRY_DAY_TIME, makes_good: EXPIRY_DAY_TIME.makes_good.slice(0, 1) }, ON_EXPIRY)
    expect(rows()[0]).toHaveTextContent('Made good by 62 points up or 58 points down')
    expect(rows()[1]).toHaveTextContent('The move that makes it good is unknown')
  })

  it('says it whole for the buyer and the seller alike', () => {
    shown({ ...TIME, makes_good: TIME.makes_good.map((each) => ({ ...each, up_paise: 255, down_paise: -255 })), missing: {} })
    expect(
      screen.getByText(
        '₹1.25 goes by 15:15 if the index is then where it is now, after its usual ups and downs; 2.55 points either way make it good. Whoever sold it keeps it only then.',
      ),
    ).toBeVisible()
  })

  it.each([
    [false, 'What time takes between 12:00 and 15:30 is not shown: on past days it did not fit the real premiums.'],
    [null, 'What time takes between 12:00 and 15:30 is not shown yet: it has not been held against real premiums.'],
  ])('shows no figure of time where its part of the day is not trusted (%s), and says why', (trusted, words) => {
    const region = shown({ ...TIME, trusted })
    expect(region).toHaveTextContent(words)
    expect(screen.queryByRole('list')).not.toBeInTheDocument()
    expect(paiseIn(region.textContent ?? '')).toEqual([6460, 1200, 5260])
    expect(region).not.toHaveTextContent(/points|%/)
  })

  it('names no hours it was not told', () => {
    const region = shown({ ...TIME, ts: THREE - 8 * 60 * MINUTE, trusted: null })
    expect(region).toHaveTextContent('What time takes at this time of day is not shown yet')
  })

  it('writes an unknown price as unknown and no figure for it', () => {
    const region = shown({ ...TIME, price_paise: null, worth_now_paise: null, time_value_paise: null, takes: [{ by: 'close', by_ts: CLOSE, paise: null }] })
    expect(region).toHaveTextContent('Its price is unknown at 15:00.')
    expect(rows()[0]).toHaveTextContent('unknown')
    expect(region).not.toHaveTextContent('₹0.00')
  })
})
