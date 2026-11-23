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
          { date: '2026-10-20', status: 'filtered', trades: 0, net_pnl_paise: 0, kept: false, removed_by: 'dte' },
          { date: '2026-10-21', status: 'traded', trades: 2, net_pnl_paise: null },
          { date: '2026-10-22', status: 'traded', trades: 2, net_pnl_paise: -761896 },
          { date: '2026-10-23', status: 'axis_untrusted', trades: 0, net_pnl_paise: null, kept: false },
        ]}
      />,
    )
    const bars = [...container.querySelectorAll('rect:not([class*="reach"])')]
    expect(bars.map((bar) => bar.getAttribute('class'))).toEqual([
      expect.stringContaining('gain'),
      expect.stringContaining('removed'),
      expect.stringContaining('loss'),
    ])
  })

  it('names each day in rupees, a filtered one as filtered, an unknown one as unknown and one never run by why', () => {
    const { container } = render(
      <DailyChart
        days={[
          { date: '2026-11-09', status: 'traded', trades: 4, net_pnl_paise: 960620, kept: true },
          { date: '2026-11-10', status: 'filtered', trades: 0, net_pnl_paise: 0, kept: false, removed_by: 'dte' },
          { date: '2026-11-11', status: 'filtered', trades: 0, net_pnl_paise: 0, kept: false },
          { date: '2026-11-12', status: 'traded', trades: 2, net_pnl_paise: null, kept: true },
          { date: '2026-11-13', status: 'axis_untrusted', trades: 0, net_pnl_paise: null, kept: false },
        ]}
      />,
    )
    const named = [...container.querySelectorAll('title')].map((title) => title.textContent)
    expect(named).toEqual([
      '2026-11-09: ₹9,606.20',
      '2026-11-10: filtered out by dte',
      '2026-11-11: filtered out',
      '2026-11-12: unknown',
      '2026-11-13: not run, strike axis untrusted',
    ])
  })

  it('spans its card, whatever the shape of the card', () => {
    render(<DailyChart days={[{ date: '2026-11-09', status: 'traded', trades: 4, net_pnl_paise: 1, kept: true }]} />)
    expect(screen.getByRole('img', { name: 'Daily P&L' })).toHaveAttribute('preserveAspectRatio', 'none')
    render(<LineChart label="Underwater" values={[0, -5]} />)
    expect(screen.getByRole('img', { name: 'Underwater' })).toHaveAttribute('preserveAspectRatio', 'none')
  })
})
