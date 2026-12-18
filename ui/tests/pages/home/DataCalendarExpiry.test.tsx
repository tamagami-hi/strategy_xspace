import { within } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { NIFTY_DAYS, NO_FILE, calendar, day, withDays } from './calendarFixtures'

const SECONDS = {
  days: [day('2026-11-03', { expiry: '2026-11-03' }), day('2026-11-02', { expiry: '2026-11-05' }), day('2026-11-06')],
}
const MINUTES = {
  days: [day('2026-11-03', { expiry: '2026-11-03' })],
  minute_days: ['2026-11-04', '2026-11-05', '2026-11-06'],
  minute_expiries: { '2026-11-04': '2026-11-05', '2026-11-05': '2026-11-05' },
  minutes_unreadable: [],
}

function marks(cell: HTMLElement) {
  return within(cell).queryAllByTitle('Expiry day').map((mark) => mark.textContent)
}

describe('expiry days on the data calendar', () => {
  beforeEach(() => localStorage.clear())

  it("marks a held day whose own chain expires that day, and no day whose chain expires later, whose expiry is unknown or that holds no file", async () => {
    const { sent } = withDays({ [NIFTY_DAYS]: json(SECONDS) })
    const november = within(await calendar()).getByRole('table', { name: 'November 2026' })
    const expiry = within(november).getByRole('link', { name: '2026-11-03: data, seconds, expiry day. Replay NIFTY on this day' })
    expect(marks(expiry)).toEqual(['◆'])
    expect(marks(within(november).getByRole('link', { name: '2026-11-02: data, seconds. Replay NIFTY on this day' }))).toEqual([])
    expect(marks(within(november).getByRole('link', { name: '2026-11-06: data, seconds. Replay NIFTY on this day' }))).toEqual([])
    expect(marks(within(november).getByRole('cell', { name: `2026-11-05: ${NO_FILE}` }))).toEqual([])
    expect(sent.filter((each) => each.path.startsWith('/api/v1/market/candle-days'))).toEqual([])
  })

  it('marks a day only the minute candles hold by the expiry its candle chain names, from the one days read', async () => {
    const { sent } = withDays({ [NIFTY_DAYS]: json(MINUTES) })
    const november = within(await calendar()).getByRole('table', { name: 'November 2026' })
    const expiry = within(november).getByRole('link', { name: '2026-11-05: data, minutes, expiry day. Replay NIFTY on this day' })
    expect(marks(expiry)).toEqual(['◆'])
    expect(marks(within(november).getByRole('link', { name: '2026-11-04: data, minutes. Replay NIFTY on this day' }))).toEqual([])
    expect(marks(within(november).getByRole('link', { name: '2026-11-06: data, minutes. Replay NIFTY on this day' }))).toEqual([])
    expect(within(november).getByRole('link', { name: '2026-11-03: data, seconds, expiry day. Replay NIFTY on this day' })).toBeInTheDocument()
    expect(sent.filter((each) => each.path.startsWith('/api/v1/market/candle-days'))).toEqual([])
  })

  it('keys the expiry mark in the legend, drawn as it is on a day', async () => {
    withDays({ [NIFTY_DAYS]: json(SECONDS) })
    const legend = within(await calendar()).getByRole('list', { name: 'Legend' })
    const item = within(legend)
      .getAllByRole('listitem')
      .find((each) => each.querySelector('strong')?.textContent === 'Expiry day')
    expect(item?.lastElementChild).toHaveTextContent("Expiry day: the underlying's nearest options expire that day, as that day's own option chain names them")
    expect(item?.firstElementChild).toHaveAttribute('aria-hidden', 'true')
    expect(item?.firstElementChild).toHaveTextContent('◆')
  })
})
