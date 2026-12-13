import { within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import type { UnderlyingEntry } from '../../../src/api/types'
import { json } from '../admin/serve'
import { CHAINS, calendar, withDays } from './calendarFixtures'
import { CATALOGUE_PATH } from './homeFixtures'

function minutesOnly(name: string, kind: 'index' | 'stock'): UnderlyingEntry {
  return {
    name,
    kind,
    exchange: 'NSE',
    instruments: [],
    untrusted_days: [],
    unregistered_days: [],
    backtestable: false,
    reasons: [{ code: 'minutes_only', instrument: null, message: `the archive holds no day of ${name}` }],
  }
}

const WITH_MINUTES_ONLY = {
  ...CHAINS,
  underlyings: [...CHAINS.underlyings, minutesOnly('FINNIFTY', 'index'), minutesOnly('TATAELXSI', 'stock')],
}

describe('the data calendar offers an index only the minute candles hold (SRC-13, row 173)', () => {
  beforeEach(() => localStorage.clear())

  it('lists it marked minutes only, beside the archive chains, and no stock', async () => {
    withDays({ [CATALOGUE_PATH]: json(WITH_MINUTES_ONLY) })
    const box = await calendar()
    const picker = within(box).getByLabelText('Underlying')
    expect(within(picker).getAllByRole('option').map((each) => each.textContent)).toEqual([
      'NIFTY',
      'BANKNIFTY',
      'FINNIFTY, minutes only',
    ])
  })

  it('draws its month from the minutes alone, in the one days read, reading no candle days', async () => {
    const { sent } = withDays({
      [CATALOGUE_PATH]: json(WITH_MINUTES_ONLY),
      'GET /api/v1/market/days?source=index:FINNIFTY': json({ days: [], minute_days: ['2019-03-28'], minutes_unreadable: [] }),
    })
    const box = await calendar()
    await userEvent.selectOptions(within(box).getByLabelText('Underlying'), 'FINNIFTY')
    const march = await within(box).findByRole('table', { name: 'March 2019' })
    expect(
      within(march).getByRole('link', { name: '2019-03-28: data, minutes. Replay FINNIFTY on this day' }),
    ).toBeInTheDocument()
    expect(sent.filter((each) => each.path === '/api/v1/market/days?source=index:FINNIFTY')).toHaveLength(1)
    expect(sent.filter((each) => each.path.startsWith('/api/v1/market/candle-days'))).toEqual([])
  })
})
