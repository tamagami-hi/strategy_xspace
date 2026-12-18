import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { MarketDay } from '../../../src/api/types/runs'
import { DayCalendar } from '../../../src/pages/runs/DayCalendar'

function day(date: string, trusted = true, expiry: string | null = null): MarketDay {
  return { date, in_store: false, seconds: 23140, expiry, schema_version: trusted ? 2 : 1, axis_trusted: trusted }
}

const DAYS = [day('2026-09-30'), day('2026-10-19'), day('2026-10-20', false), day('2026-11-02')]

describe('the day calendar', () => {
  it('marks each archived day of the range, and those whose strike axis may be wrong', () => {
    render(<DayCalendar label="index:NIFTY" days={DAYS} from="2026-10-19" to="2026-10-28" />)
    const october = screen.getByRole('table', { name: 'October 2026' })
    expect(within(october).getByRole('cell', { name: '2026-10-19, in the archive' })).toHaveTextContent('19')
    expect(within(october).getByRole('cell', { name: '2026-10-20, in the archive, strike axis untrusted' })).toHaveTextContent('20')
    expect(within(october).getByRole('cell', { name: '2026-10-21, not in the archive' })).toHaveTextContent('21')
    expect(within(october).getByRole('cell', { name: '2026-10-01, outside the range' })).toHaveTextContent('1')
    expect(screen.getByText('index:NIFTY: 2 days in the archive in this range')).toBeInTheDocument()
  })

  it('starts each week on Monday, with blank cells before the first of the month', () => {
    render(<DayCalendar label="stocks" days={DAYS} from="2026-10-01" to="2026-10-31" />)
    const october = screen.getByRole('table', { name: 'October 2026' })
    const firstWeek = within(october).getAllByRole('row')[1]
    expect(within(firstWeek).getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['', '', '', '1', '2', '3', '4'])
    expect(within(october).getAllByRole('columnheader').map((cell) => cell.textContent)).toEqual([
      'Mon',
      'Tue',
      'Wed',
      'Thu',
      'Fri',
      'Sat',
      'Sun',
    ])
  })

  it('draws only the months the range has archived days in', () => {
    render(<DayCalendar label="stocks" days={DAYS} from="2020-01-01" to="2030-12-31" />)
    expect(screen.getAllByRole('table').map((table) => table.getAttribute('aria-label'))).toEqual([
      'September 2026',
      'October 2026',
      'November 2026',
    ])
  })

  it('says one archived day in the singular', () => {
    render(<DayCalendar label="index:NIFTY" days={DAYS} from="2026-10-19" to="2026-10-19" />)
    expect(screen.getByText('index:NIFTY: 1 day in the archive in this range')).toBeInTheDocument()
  })

  it('says when the range holds no archived day', () => {
    render(<DayCalendar label="stocks" days={DAYS} from="2020-01-01" to="2020-12-31" />)
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
    expect(screen.getByText('stocks: no day in the archive in this range')).toBeInTheDocument()
  })

  it("marks a day whose own chain expires that day, and no day whose expiry is later or unknown, with a key", () => {
    const days = [day('2026-10-19', true, '2026-10-20'), day('2026-10-20', true, '2026-10-20'), day('2026-10-21')]
    render(<DayCalendar label="INDICES/NIFTY" days={days} from="2026-10-19" to="2026-10-28" />)
    const october = screen.getByRole('table', { name: 'October 2026' })
    const expiry = within(october).getByRole('cell', { name: '2026-10-20, in the archive, expiry day' })
    expect(within(expiry).getByTitle('Expiry day')).toHaveTextContent('◆')
    for (const name of ['2026-10-19, in the archive', '2026-10-21, in the archive']) {
      expect(within(within(october).getByRole('cell', { name })).queryByTitle('Expiry day')).toBeNull()
    }
    expect(screen.getByText(/the underlying's nearest options expire that day/)).toHaveTextContent('◆ Expiry day:')
  })
})
