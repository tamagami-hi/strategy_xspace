import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { PeriodBars } from '../../../src/results/summary/PeriodBars'
import { monthsOf, weeksOf } from '../../../src/results/summary/periods'
import { keyed } from './made'

const FEW = weeksOf(keyed({ '2026-W02': -400_000, '2026-W03': 100_000, '2026-W04': 250_000 }))

function stops() {
  return screen.getAllByRole('button').filter((bar) => bar.tabIndex === 0)
}

function focused() {
  return document.activeElement?.getAttribute('aria-label')
}

function names() {
  return screen.getAllByRole('button').flatMap((bar) => bar.lastElementChild?.textContent || [])
}

describe('the names under the bars', () => {
  it('are as many as the axis has room for, fewer when each has its year', () => {
    const months = (years: number) =>
      monthsOf(keyed(Object.fromEntries(Array.from({ length: years * 12 }, (_, at) => [`${2020 + Math.floor(at / 12)}-${String((at % 12) + 1).padStart(2, '0')}`, 100]))))
    const { rerender } = render(<PeriodBars label="Profit by month" periods={months(1)} room={30} onOpen={vi.fn()} />)
    expect(names()).toEqual(['Jan', 'Mar', 'May', 'Jul', 'Sep', 'Nov'])
    rerender(<PeriodBars label="Profit by month" periods={months(3)} room={30} onOpen={vi.fn()} />)
    expect(names()).toEqual(['Jan 20', 'Oct 20', 'Jul 21', 'Apr 22'])
  })
})

describe('the bars of the weeks and months, from the keyboard', () => {
  it('are one stop of the Tab key however many they are', () => {
    const weeks = Object.fromEntries(
      Array.from({ length: 410 }, (_, at) => [`${2019 + Math.floor(at / 52)}-W${String((at % 52) + 1).padStart(2, '0')}`, at * 100]),
    )
    render(<PeriodBars label="Profit by week" periods={weeksOf(keyed(weeks))} room={72} onOpen={vi.fn()} />)
    expect(screen.getAllByRole('button')).toHaveLength(410)
    expect(stops()).toHaveLength(1)
  })

  it('move with the arrow keys, Home and End, each saying its own words, and open with Enter', async () => {
    const onOpen = vi.fn()
    render(<PeriodBars label="Profit by week" periods={FEW} room={72} onOpen={onOpen} />)
    await userEvent.tab()
    expect(focused()).toBe('Week of 5 January 2026: -₹4,000. Open its trades')
    await userEvent.keyboard('{ArrowRight}')
    expect(focused()).toBe('Week of 12 January 2026: ₹1,000. Open its trades')
    expect(stops().map((bar) => bar.getAttribute('aria-label'))).toEqual([focused()])
    await userEvent.keyboard('{End}')
    expect(focused()).toMatch(/^Week of 19 January 2026/)
    await userEvent.keyboard('{ArrowRight}')
    expect(focused()).toMatch(/^Week of 19 January 2026/)
    await userEvent.keyboard('{ArrowLeft}{Enter}')
    expect(onOpen).toHaveBeenCalledExactlyOnceWith(FEW[1])
    await userEvent.keyboard('{Home}{ArrowLeft}')
    expect(focused()).toMatch(/^Week of 5 January 2026/)
  })

  it('keep a stop when a new view has fewer of them', async () => {
    const { rerender } = render(<PeriodBars label="Profit by week" periods={FEW} room={72} onOpen={vi.fn()} />)
    await userEvent.tab()
    await userEvent.keyboard('{End}')
    rerender(<PeriodBars label="Profit by week" periods={FEW.slice(0, 1)} room={72} onOpen={vi.fn()} />)
    expect(stops()).toHaveLength(1)
  })
})
