import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { Tiles, Unverified } from '../../src/results/Tiles'
import { LOT, metrics } from './fixtures'

function tile(name: string) {
  return within(screen.getByRole('group', { name }))
}

describe('the headline tiles', () => {
  it('show each value with its sample size, the days covered and the drawdown episode', () => {
    render(<Tiles metrics={metrics(-346903, 13)} />)
    expect(screen.getByRole('group', { name: 'Net P&L' })).toHaveTextContent('Net P&L-₹3,469.037 days · excl. brokerage')
    expect(tile('Trades').getByText('13')).toBeInTheDocument()
    expect(tile('Win rate').getByText('69.2%')).toBeInTheDocument()
    expect(tile('Win rate').getByText('13 trades')).toBeInTheDocument()
    expect(tile('Average win').getByText('9 wins')).toBeInTheDocument()
    expect(tile('Charges').getByText('26 fills')).toBeInTheDocument()
    expect(tile('Days traded').getByText('7 days · of 7 days covered')).toBeInTheDocument()
    expect(tile('Best day').getByText('7 days · 2026-10-19')).toBeInTheDocument()
    expect(tile('Maximum drawdown').getByText('7 days · 2026-10-23 to 2026-10-28, not yet recovered')).toBeInTheDocument()
    expect(tile('Percentage slippage').getByText('₹1,229.76')).toBeInTheDocument()
  })

  it('say "unset" for an unset slippage percentage, "unknown" for an unknown value, and no brokerage label with a plan', () => {
    const unset = metrics(-346903, 13, ['slippage % not set'])
    unset.net_pnl = { ...unset.net_pnl, value: null }
    render(<Tiles metrics={unset} />)
    expect(tile('Percentage slippage').getByText('unset')).toBeInTheDocument()
    expect(tile('Net P&L').getByText('unknown')).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Net P&L' })).not.toHaveTextContent('excl. brokerage')
  })

  it('name the unverified charge rows a run used, only when the metrics say so', () => {
    const rows = [
      { id: 3, exchange: 'NSE', instrument_kind: 'index_option', component: 'stt', side: 'sell', effective_from: '2026-04-01', verified: false },
      { id: 21, exchange: 'NSE', instrument_kind: 'index_option', component: 'sebi_fee', side: 'both', effective_from: '2019-04-01', verified: true },
    ]
    const { rerender } = render(<Unverified metrics={metrics(0, 1, ['charges from unverified rates'])} rows={rows} lots={[]} />)
    expect(screen.getByRole('note')).toHaveTextContent('Charged from unverified rates: stt (NSE index_option, sell, from 2026-04-01)')
    expect(screen.getByRole('note')).not.toHaveTextContent('sebi_fee')
    rerender(<Unverified metrics={metrics(0, 1, [])} rows={rows} lots={[]} />)
    expect(screen.queryByRole('note')).not.toBeInTheDocument()
  })

  it('name each unverified lot-size row a run traded, and none once the row is verified', () => {
    const { rerender } = render(<Unverified metrics={metrics(0, 1, [])} rows={[]} lots={[LOT]} />)
    expect(screen.queryByRole('note')?.textContent).toBe(
      'Lot size from an unverified row: 65, NIFTY index_option, from the expiry 2026-01-06',
    )
    const older = { ...LOT, id: 1, lot_size: 75, first_expiry: '2025-01-02' }
    rerender(<Unverified metrics={metrics(0, 1, ['charges from unverified rates'])} rows={[]} lots={[older, LOT]} />)
    expect(screen.queryByRole('note')?.textContent).toBe(
      'Lot sizes from unverified rows: 75, NIFTY index_option, from the expiry 2025-01-02; ' +
        '65, NIFTY index_option, from the expiry 2026-01-06. Charged from unverified rates',
    )
    rerender(<Unverified metrics={metrics(0, 1, [])} rows={[]} lots={[{ ...LOT, verified: true }]} />)
    expect(screen.queryByRole('note')).not.toBeInTheDocument()
  })
})
