import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { RunFields } from '../../../src/pages/runs/RunFields'
import { EMPTY_FORM, type RunForm } from '../../../src/pages/runs/setup'

function Form({ candles = false }: { candles?: boolean }) {
  const [form, setForm] = useState<RunForm>(EMPTY_FORM)
  return (
    <>
      <RunFields form={form} onChange={(change) => setForm({ ...form, ...change })} plans={[]} namePlaceholder="" candles={candles} />
      <output>{form.barTimeframe}</output>
    </>
  )
}

describe('the run fields', () => {
  it('disables ohlc and hybrid until candles exist, and asks no bar timeframe per second', () => {
    render(<Form />)
    expect(screen.getByRole('radio', { name: 'per second' })).toBeChecked()
    expect(screen.getByRole('radio', { name: 'ohlc: no candle data yet' })).toBeDisabled()
    expect(screen.getByRole('radio', { name: 'hybrid: no candle data yet' })).toBeDisabled()
    expect(screen.queryByLabelText('Bar timeframe')).not.toBeInTheDocument()
  })

  it('asks the bar timeframe once a mode with bars is chosen, with none chosen for the user', async () => {
    render(<Form candles />)
    await userEvent.click(screen.getByRole('radio', { name: 'ohlc' }))
    const timeframe = screen.getByLabelText('Bar timeframe')
    expect(timeframe).toHaveValue('')
    await userEvent.selectOptions(timeframe, '5m')
    expect(screen.getByRole('status')).toHaveTextContent('5m')
  })

  it('offers next_bar_open only with bars', async () => {
    render(<Form candles />)
    expect(screen.getByRole('radio', { name: 'next_bar_open' })).toBeDisabled()
    await userEvent.click(screen.getByRole('radio', { name: 'hybrid' }))
    expect(screen.getByRole('radio', { name: 'next_bar_open' })).toBeEnabled()
  })

  it('explains each fill model and preselects the next touch', () => {
    render(<Form />)
    expect(screen.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
    expect(screen.getByText('Decided at one second, filled at the next captured second: a buy at the ask, a sale at the bid.')).toBeInTheDocument()
    expect(screen.getByText("Filled at the decision second's bid or ask: no latency.")).toBeInTheDocument()
    expect(screen.getByText("Filled at the decision second's last traded price: it ignores the spread.")).toBeInTheDocument()
    expect(screen.getByText("Filled at the next bar's open, in OHLC mode.")).toBeInTheDocument()
  })

  it("gives each fill model its explanation as the radio's description", () => {
    render(<Form candles />)
    expect(screen.getByRole('radio', { name: "next second's bid or ask" })).toHaveAccessibleDescription(
      'Decided at one second, filled at the next captured second: a buy at the ask, a sale at the bid.',
    )
    expect(screen.getByRole('radio', { name: "the same second's bid or ask, optimistic" })).toHaveAccessibleDescription(
      "Filled at the decision second's bid or ask: no latency.",
    )
    expect(screen.getByRole('radio', { name: 'next_bar_open' })).toHaveAccessibleDescription("Filled at the next bar's open, in OHLC mode.")
  })

  it('says what no capital and no brokerage plan mean', () => {
    render(<Form />)
    expect(screen.getByText('No capital: P&L-only metrics')).toBeInTheDocument()
    expect(screen.getByRole('option', { name: 'none (excl. brokerage)' })).toBeInTheDocument()
  })
})
