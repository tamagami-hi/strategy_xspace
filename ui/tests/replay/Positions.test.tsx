import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { Positions } from '../../src/replay/Positions'
import { INSTRUMENT_72 } from '../results/fixtures'
import { json, renderWithClient, serve } from '../pages/admin/serve'

const POSITION = { leg: 1, security_id: 72, qty: -65, avg_paise: 10_170, ltp_paise: 9_000, pnl_paise: 76_050 }
const PNL = { realised_paise: 123_456_78, unrealised_paise: -5_000, charges_paise: 6_203, slippage_paise: 1_500, slippage_pct_paise: 2_500 }

function cells(name: string) {
  const row = screen.getByRole('cell', { name }).closest('tr')
  if (!row) {
    throw new Error(`no row holds ${name}`)
  }
  return within(row)
    .getAllByRole('cell')
    .map((cell) => cell.textContent)
}

describe('Positions', () => {
  it('shows each position in rupees, by its instrument', async () => {
    serve({ 'GET /api/v1/market/instruments/72': json(INSTRUMENT_72) })
    renderWithClient(<Positions positions={[POSITION]} pnl={PNL} fills={1} />)
    await screen.findByText('NIFTY ₹25,000.00 CE 2026-10-20')
    expect(cells('-65')).toEqual(['1', 'NIFTY ₹25,000.00 CE 2026-10-20', '-65', '₹101.70', '₹90.00', '₹760.50'])
    expect(screen.getAllByRole('columnheader').map((header) => header.textContent)[1]).toBe('Instrument')
  })

  it('says an unknown price, P&L and instrument are unknown, never a zero', async () => {
    serve({})
    renderWithClient(<Positions positions={[{ ...POSITION, ltp_paise: null, pnl_paise: null }]} pnl={PNL} fills={1} />)
    await screen.findByText('unknown', { selector: 'td:nth-child(2)' })
    expect(cells('-65')).toEqual(['1', 'unknown', '-65', '₹101.70', 'unknown', 'unknown'])
  })

  it('shows realised, unrealised, charges and slippage, with their basis', () => {
    render(<Positions positions={[]} pnl={PNL} fills={3} />)
    expect(screen.getByRole('group', { name: 'Realised' })).toHaveTextContent('₹1,23,456.78')
    expect(screen.getByRole('group', { name: 'Unrealised' })).toHaveTextContent('-₹50.00')
    expect(screen.getByRole('group', { name: 'Charges' })).toHaveTextContent('₹62.03')
    expect(screen.getByRole('group', { name: 'Charges' })).toHaveTextContent('3 fills · excl. brokerage')
    expect(screen.getByRole('group', { name: 'Measured slippage' })).toHaveTextContent('₹15.00')
  })

  it('says one fill in the singular', () => {
    render(<Positions positions={[]} pnl={PNL} fills={1} />)
    expect(screen.getByRole('group', { name: 'Charges' })).toHaveTextContent('1 fill · excl. brokerage')
  })

  it('names the brokerage plan in the charges basis when the replay has one', () => {
    render(<Positions positions={[]} pnl={PNL} fills={3} plan="the flat plan" />)
    expect(screen.getByRole('group', { name: 'Charges' })).toHaveTextContent('3 fills · brokerage by the flat plan')
    expect(screen.getByRole('group', { name: 'Charges' })).not.toHaveTextContent('excl. brokerage')
  })

  it("shows the version's slippage percentage as its own line, moving no other", () => {
    render(<Positions positions={[]} pnl={PNL} fills={3} />)
    const line = screen.getByRole('group', { name: 'Percentage slippage' })
    expect(line).toHaveTextContent('₹25.00')
    expect(line).toHaveTextContent('moves no decision')
    expect(screen.getByRole('group', { name: 'Measured slippage' })).toHaveTextContent('₹15.00')
    expect(screen.getByRole('group', { name: 'Realised' })).toHaveTextContent('₹1,23,456.78')
  })

  it('shows an unset slippage percentage as unset, never 0', () => {
    render(<Positions positions={[]} pnl={{ ...PNL, slippage_pct_paise: null }} fills={0} />)
    expect(screen.getByRole('group', { name: 'Percentage slippage' })).toHaveTextContent('unset')
  })

  it('shows a percentage of nothing yet as zero, since the version set one', () => {
    render(<Positions positions={[]} pnl={{ ...PNL, slippage_pct_paise: 0 }} fills={0} />)
    expect(screen.getByRole('group', { name: 'Percentage slippage' })).toHaveTextContent('₹0.00')
  })

  it('says measured slippage it was not given is unknown, not unset', () => {
    render(<Positions positions={[]} pnl={{ ...PNL, slippage_paise: null }} fills={0} />)
    expect(screen.getByRole('group', { name: 'Measured slippage' })).toHaveTextContent('unknown')
  })

  it('says a replay does not name its cost rows, and shows no sum before a state has come', () => {
    render(<Positions positions={[]} pnl={null} fills={0} />)
    expect(screen.getByText('The replay does not say whether its cost rows are verified.')).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Realised' })).not.toHaveTextContent('₹')
  })
})
