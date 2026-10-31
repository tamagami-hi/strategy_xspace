import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { DailyChart, LineChart, segments, underwater } from '../../src/results/Charts'

describe('the charts', () => {
  it('breaks a line at an unknown value instead of drawing a zero', () => {
    expect(segments([1, 2, null, 4, null, null, 7])).toEqual([
      [
        { at: 0, value: 1 },
        { at: 1, value: 2 },
      ],
      [{ at: 3, value: 4 }],
      [{ at: 6, value: 7 }],
    ])
    const { container } = render(<LineChart label="Equity" values={[0, 5, null, 3]} />)
    expect(screen.getByRole('img', { name: 'Equity' })).toBeInTheDocument()
    expect(container.querySelectorAll('polyline')).toHaveLength(2)
  })

  it('draws the underwater curve from the running peak, unknown after an unknown day', () => {
    expect(underwater([0, 100, 40, 120, 90])).toEqual([0, 0, -60, 0, -30])
    expect(underwater([-50, 20, null, 30])).toEqual([-50, 0, null, null])
  })

  it('draws a bar per known day, a removed day hollow, and none for an unknown one', () => {
    const { container } = render(
      <DailyChart
        days={[
          { date: '2026-10-19', status: 'traded', trades: 2, net_pnl_paise: 173486, kept: true },
          { date: '2026-10-20', status: 'no_trade', trades: 0, net_pnl_paise: 0, kept: false },
          { date: '2026-10-21', status: 'traded', trades: 2, net_pnl_paise: null },
          { date: '2026-10-22', status: 'traded', trades: 2, net_pnl_paise: -761896 },
        ]}
      />,
    )
    const bars = [...container.querySelectorAll('rect')]
    expect(bars.map((bar) => bar.querySelector('title')?.textContent)).toEqual([
      '2026-10-19: 173486 paise',
      '2026-10-20: 0 paise',
      '2026-10-22: -761896 paise',
    ])
    expect(bars.map((bar) => bar.getAttribute('class'))).toEqual([
      expect.stringContaining('gain'),
      expect.stringContaining('removed'),
      expect.stringContaining('loss'),
    ])
  })
})
