import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { RunFields } from '../../../src/pages/runs/RunFields'
import { type DataOffer, chosenData } from '../../../src/pages/runs/dataChoice'
import { EMPTY_FORM, type RunForm } from '../../../src/pages/runs/setup'

const BOTH_HELD = { seconds: null, minutes: null }
const SECONDS_ONLY = { seconds: null, minutes: 'no minute candles of NIFTY in this range' }

function Form({ offer = SECONDS_ONLY, oneMinuteOnly = null }: { offer?: DataOffer; oneMinuteOnly?: string | null }) {
  const [form, setForm] = useState<RunForm>(EMPTY_FORM)
  const data = chosenData(form.data, offer, true)
  return (
    <>
      <RunFields
        form={form}
        onChange={(change) => setForm({ ...form, ...change })}
        plans={[]}
        namePlaceholder=""
        choice={{ offer, data, oneMinuteOnly, withBoth: true }}
      />
      <output>{[form.barTimeframe, form.candlePath, form.candleSlippage, form.candleIv].join(' ')}</output>
    </>
  )
}

describe('the run fields', () => {
  it('offers minutes and both only where the data holds them, saying why not, and asks no candle field per second', () => {
    render(<Form />)
    expect(screen.getByRole('radio', { name: 'Seconds: the archive, per second' })).toBeChecked()
    expect(screen.getByRole('radio', { name: 'Minutes: FYERS candles: no minute candles of NIFTY in this range' })).toBeDisabled()
    expect(screen.getByRole('radio', { name: 'Both, side by side: needs both seconds and minutes' })).toBeDisabled()
    expect(screen.queryByLabelText('Bar timeframe')).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Candle path')).not.toBeInTheDocument()
  })

  it('asks every candle field once minutes are chosen, with none chosen for the user', async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    for (const label of ['Bar timeframe', 'Candle path', 'IV form']) {
      expect(screen.getByLabelText(label)).toHaveValue('')
    }
    expect(screen.getByLabelText('Candle slippage, paise')).toHaveValue('')
    expect(screen.queryByRole('radiogroup', { name: 'Fill model' })).not.toBeInTheDocument()
    expect(screen.getByText("The minutes run fills at the next bar's open (next_bar_open).")).toBeInTheDocument()
    expect(screen.getAllByRole('option').map((option) => option.textContent)).toEqual(
      expect.arrayContaining(['1m', '3m', '5m', '10m', '15m', '30m', '60m']),
    )
    expect(screen.queryByRole('option', { name: '1d' })).not.toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '5m')
    await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'low_first')
    await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '50')
    await userEvent.selectOptions(screen.getByLabelText('IV form'), 'black76')
    expect(screen.getByRole('status')).toHaveTextContent('5m low_first 50 black76')
    const paths = within(screen.getByLabelText('Candle path')).getAllByRole('option')
    expect(paths.map((option) => option.getAttribute('value'))).toEqual(['', 'adverse', 'low_first', 'high_first'])
  })

  it('asks the fill model and the candles both when both are chosen, and says what Both does', async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Both, side by side' }))
    expect(screen.getByRole('radiogroup', { name: 'Fill model' })).toBeInTheDocument()
    expect(screen.getByLabelText('Bar timeframe')).toBeInTheDocument()
    expect(
      screen.getByText(
        'Both queues a seconds run and a minutes run of this version over this range, each on its own data only, and opens them together in Compare, which names the days only one holds.',
      ),
    ).toBeInTheDocument()
  })

  it('offers only 1m to a strategy that counts minutes, and says why in the refusal\'s own words', async () => {
    render(<Form offer={BOTH_HELD} oneMinuteOnly="spike() counts one-minute candles" />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    const timeframes = within(screen.getByLabelText('Bar timeframe')).getAllByRole('option')
    expect(timeframes.map((option) => option.textContent)).toEqual(['choose one', '1m'])
    expect(
      screen.getByText('3m to 60m are not offered: spike() counts one-minute candles, which a 3m to 60m ohlc run does not walk'),
    ).toBeInTheDocument()
  })

  it('names a candle slippage that is not a whole number of paise', async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '0.5')
    expect(screen.getByText('The candle slippage is a whole number of paise, 0 or more')).toBeInTheDocument()
  })

  it('explains each fill model and preselects the next touch', () => {
    render(<Form />)
    expect(screen.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
    expect(screen.getByText('Decided at one second, filled at the next captured second: a buy at the ask, a sale at the bid.')).toBeInTheDocument()
    expect(screen.getByText("Filled at the decision second's bid or ask: no latency.")).toBeInTheDocument()
    expect(screen.getByText("Filled at the decision second's last traded price: it ignores the spread.")).toBeInTheDocument()
  })

  it("gives each fill model its explanation as the radio's description", () => {
    render(<Form />)
    expect(screen.getByRole('radio', { name: "next second's bid or ask" })).toHaveAccessibleDescription(
      'Decided at one second, filled at the next captured second: a buy at the ask, a sale at the bid.',
    )
    expect(screen.getByRole('radio', { name: "the same second's bid or ask, optimistic" })).toHaveAccessibleDescription(
      "Filled at the decision second's bid or ask: no latency.",
    )
  })

  it('says what no capital and no brokerage plan mean', () => {
    render(<Form />)
    expect(screen.getByText('No capital: P&L-only metrics')).toBeInTheDocument()
    expect(screen.getByRole('option', { name: 'none (excl. brokerage)' })).toBeInTheDocument()
  })
})
