import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { DayRow } from '../../src/api/types'
import { dayStatusText, isLost } from '../../src/format/dayStatus'
import { LostDays } from '../../src/results/LostDays'
import { DAY } from './fixtures'

const LOST: DayRow = { ...(DAY as DayRow), status: 'no_data', kept: false, gross_pnl_paise: null, net_pnl_paise: null }
const NO_FILE: DayRow = { ...LOST, date: '2026-10-21', first_entry_ts: null }

describe('a day whose market data was lost', () => {
  it('is a no-data day that had an entry, and reads as such', () => {
    expect([isLost(LOST), isLost(NO_FILE), isLost(DAY as DayRow)]).toEqual([true, false, false])
    expect(dayStatusText(LOST)).toBe('data lost')
    expect(dayStatusText(NO_FILE)).toBe('no data')
    expect(dayStatusText(DAY as DayRow)).toBe('traded')
  })

  it('is a no-data day that the run read, though it opened nothing that day', () => {
    const held: DayRow = { ...NO_FILE, data_source: 'candles' }
    expect(isLost(held)).toBe(true)
    expect(dayStatusText(held)).toBe('data lost')
    render(<LostDays days={[DAY as DayRow, held]} />)
    expect(screen.getByRole('note')).toHaveTextContent(
      `The market data of 1 day was lost before its exits could be priced, so it is left out of every figure: ${held.date}`,
    )
  })

  it('is named, each one, above the result', () => {
    render(<LostDays days={[LOST, NO_FILE, { ...LOST, date: '2026-10-23' }]} />)
    expect(screen.getByRole('note')).toHaveTextContent(
      `The market data of 2 days was lost before their exits could be priced, so they are left out of every figure: ${LOST.date}, 2026-10-23`,
    )
  })

  it('says nothing when there is none', () => {
    const { container } = render(<LostDays days={[NO_FILE]} />)
    expect(container).toBeEmptyDOMElement()
  })
})
