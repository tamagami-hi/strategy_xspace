import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { DayEnd } from '../../src/replay/DayEnd'

function figure(name: string) {
  return within(screen.getByRole('group', { name })).getByText(/₹|unknown|^\d+$/)
}

describe('DayEnd', () => {
  it('tones the net and gross P&L by their sign, and never the charges or an unknown', () => {
    render(
      <DayEnd
        summary={{
          net_pnl: { value: -12_345, n: 1, unit: 'paise' },
          gross_pnl: { value: 45_600, n: 1, unit: 'paise' },
          charges: { value: 6_203, n: 1, unit: 'paise' },
          trades: { value: 2, n: 2, unit: 'count' },
          labels: [],
        }}
      />,
    )
    expect(figure('Net P&L')).toHaveAttribute('data-tone', 'loss')
    expect(figure('Gross P&L')).toHaveAttribute('data-tone', 'gain')
    expect(figure('Charges')).not.toHaveAttribute('data-tone')
    expect(figure('Trades')).not.toHaveAttribute('data-tone')
  })

  it('says an unknown net P&L in words, with no tone', () => {
    render(<DayEnd summary={{ net_pnl: { value: null, n: 1, unit: 'paise' }, labels: [] }} />)
    expect(figure('Net P&L')).toHaveTextContent('unknown')
    expect(figure('Net P&L')).not.toHaveAttribute('data-tone')
  })
})
