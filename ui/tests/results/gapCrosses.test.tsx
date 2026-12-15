import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { DayRow } from '../../src/api/types'
import { DAY_COLUMNS, dayColumns } from '../../src/results/DaysTab'
import { GapCrosses, gapsByDate } from '../../src/results/GapCrosses'
import { DAY } from './fixtures'

const GAPS = [
  { date: '2026-11-05', longest_gap_seconds: 252 },
  { date: '2026-11-03', longest_gap_seconds: 7 },
]

function crossedOf(columns: ReturnType<typeof dayColumns>) {
  return columns.find((column) => column.key === 'crossed')
}

describe('the days a crossing bridged an unknown gap', () => {
  it('are marked on the Days tab with each one its longest gap', () => {
    const crossed = crossedOf(dayColumns(undefined, gapsByDate(GAPS)))
    expect(crossed?.header).toBe('Crossed after a gap')
    const day = (date: string) => ({ ...(DAY as DayRow), date })
    expect(crossed?.cell(day('2026-11-05'))).toBe('4 min 12 s')
    expect(crossed?.cell(day('2026-11-03'))).toBe('7 s')
    expect(crossed?.cell(day('2026-11-04'))).toBe('')
  })

  it('add no column to a run that has none or was written before them', () => {
    expect(crossedOf(DAY_COLUMNS)).toBeUndefined()
    expect(crossedOf(dayColumns(undefined, gapsByDate([])))).toBeUndefined()
    expect(crossedOf(dayColumns(undefined, gapsByDate(null)))).toBeUndefined()
  })

  it('are named in one line above the result that opens the Days tab', async () => {
    const open = vi.fn()
    render(<GapCrosses gaps={GAPS} onOpen={open} />)
    expect(screen.getByRole('note')).toHaveTextContent(
      'A crossing fired across an unknown sample on 2 days, the longest gap 4 min 12 s: each is marked on the Days tab.',
    )
    await userEvent.click(screen.getByRole('button', { name: 'Open the Days tab' }))
    expect(open).toHaveBeenCalledOnce()
  })

  it('say nothing when there is none', () => {
    const { container } = render(<GapCrosses gaps={null} onOpen={() => undefined} />)
    expect(container).toBeEmptyDOMElement()
  })
})
