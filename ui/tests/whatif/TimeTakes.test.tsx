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

  it('puts the move that makes it good beside every figure, and says once why no other does', () => {
    const region = shown(TIME)
    expect(rows().map((row) => row.lastElementChild?.textContent)).toEqual([
      '2.55 points down make it good',
      '5.1 points down make it good',
      '43.15 points down make it good',
      '52.6 points down make it good',
    ])
    expect(region.textContent?.match(/no move up/gi)).toEqual(['No move up'])
    expect(within(region).getByText(/^No move up makes it good\./)).toBeVisible()
  })

  it('names both moves where both exist, and says when a move is not worked out', () => {
    const region = shown({ ...EXPIRY_DAY_TIME, makes_good: EXPIRY_DAY_TIME.makes_good.slice(0, 1) }, ON_EXPIRY)
    expect(rows()[0]).toHaveTextContent('62 points up or 58 points down make it good')
    expect(rows()[1]).toHaveTextContent('The move that makes it good is unknown')
    expect(region).not.toHaveTextContent(/no move/i)
  })

  it('says in the row itself what does not hold for all of them', () => {
    const [quarter, ...others] = TIME.makes_good
    const region = shown({ ...TIME, makes_good: [{ ...quarter, up_paise: 100, down_paise: null }, { ...others[0], up_paise: 510, down_paise: -510 }, ...others.slice(1)] })
    expect(rows()[0]).toHaveTextContent('1 point up makes it good, the move down is unknown')
    expect(rows()[1]).toHaveTextContent('5.1 points either way make it good')
    expect(rows()[2]).toHaveTextContent('43.15 points down make it good, no move up does')
    expect(region).not.toHaveTextContent('No move up')
  })

  it('says why no move is worked out for a time too far ahead, and calls only the others impossible', () => {
    const [quarter, , ...others] = TIME.makes_good
    const missing = { ...TIME.missing, 'makes_good.close': 'not_measured_so_far_ahead' } as const
    const region = shown({ ...TIME, makes_good: [quarter, { by: 'close', by_ts: CLOSE, up_paise: null, down_paise: null }, ...others], missing })
    expect(rows()[0]).toHaveTextContent('2.55 points down make it good, no move up does')
    expect(rows()[1]).toHaveTextContent('The move that makes it good is unknown: the rule was not measured so far ahead')
    expect(region).not.toHaveTextContent('No move up makes it good.')
  })

  it('calls a move unknown that is missing without a reason, and never impossible', () => {
    const region = shown({ ...TIME, missing: {} })
    expect(rows()[0]).toHaveTextContent('2.55 points down make it good, the move up is unknown')
    expect(region).not.toHaveTextContent(/no move/i)
  })

  it('says under which condition it goes, for the buyer and the seller alike, and names no figure twice', () => {
    const region = shown(TIME)
    expect(screen.getByText('This goes if the index is then where it is now, after its usual ups and downs. Whoever sold it keeps it only then.')).toBeVisible()
    expect(region.textContent?.match(/₹1\.25/g)).toHaveLength(1)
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
