import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { CandleFields } from '../../../src/pages/runs/DataFields'
import { DataGroups, DataPick } from '../../../src/pages/runs/DataSection'
import { FillFields } from '../../../src/pages/runs/FillFields'
import { RunFields } from '../../../src/pages/runs/RunFields'
import { type DataOffer, chosenData } from '../../../src/pages/runs/dataChoice'
import { candleNote, dataGroups, isHybrid } from '../../../src/pages/runs/dataGroups'
import { EMPTY_FORM, type RunForm } from '../../../src/pages/runs/setup'

const BOTH_HELD = { seconds: null, minutes: null }
const SECONDS_ONLY = { seconds: null, minutes: 'no minute candles of NIFTY in this range' }

function Form({ offer = SECONDS_ONLY, oneMinuteOnly = null }: { offer?: DataOffer; oneMinuteOnly?: string | null }) {
  const [form, setForm] = useState<RunForm>(EMPTY_FORM)
  const onChange = (change: Partial<RunForm>) => setForm((current) => ({ ...current, ...change }))
  const data = chosenData(form.data, offer, true)
  const fills = offer.seconds === null && offer.minutes === null
  const choice = { offer, data, oneMinuteOnly, withBoth: true, fills }
  return (
    <>
      <DataPick choice={choice} otherDays={form.otherDays} onChange={onChange} />
      <DataGroups
        groups={dataGroups(data, isHybrid(data, fills, form.otherDays))}
        sectioned={false}
        seconds={<FillFields fill={form} onChange={onChange} />}
        minutes={<CandleFields form={form} onChange={onChange} choice={choice} note={candleNote(data)} />}
      />
      <RunFields form={form} onChange={onChange} plans={[]} namePlaceholder="" />
      <output>{[form.barTimeframe, form.candlePath, form.candleSlippage, form.candleIv].join(' ')}</output>
    </>
  )
}

describe('the data and run fields', () => {
  it('offers minutes and both only where the data holds them, saying why not, and asks no candle field per second', () => {
    render(<Form />)
    expect(screen.getByRole('radio', { name: 'Seconds: the archive, per second' })).toBeChecked()
    expect(screen.getByRole('radio', { name: 'Minutes: FYERS candles: no minute candles of NIFTY in this range' })).toBeDisabled()
    expect(screen.getByRole('radio', { name: 'Both, side by side: needs both seconds and minutes' })).toBeDisabled()
    expect(screen.queryByLabelText('Bar timeframe')).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Candle path')).not.toBeInTheDocument()
    expect(screen.queryByRole('checkbox', { name: /^Run the days only/ })).not.toBeInTheDocument()
  })

  it('asks every candle field once minutes are chosen, with none chosen for the user, and no fill model', async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    for (const label of ['Bar timeframe', 'Candle path', 'IV form']) {
      expect(screen.getByLabelText(label)).toHaveValue('')
    }
    expect(screen.getByLabelText('Candle slippage, paise')).toHaveValue('')
    expect(screen.queryByRole('radiogroup', { name: 'Fill model' })).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Fill delay, seconds')).not.toBeInTheDocument()
    expect(screen.getByText(/^In a minutes run a stop, a target or a trail .* fills at its level .* that is the next bar's open \(next_bar_open\)\. There is no delay\.$/)).toBeInTheDocument()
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

  it('asks the fill model and the candles each under its own run when both are chosen, and says what Both does', async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Both, side by side' }))
    const seconds = within(screen.getByRole('group', { name: 'The seconds run: the days the archive holds' }))
    const minutes = within(screen.getByRole('group', { name: 'The minutes run: the days the candles hold' }))
    expect(seconds.getByRole('radiogroup', { name: 'Fill model' })).toBeInTheDocument()
    expect(minutes.getByLabelText('Bar timeframe')).toBeInTheDocument()
    expect(screen.queryByRole('checkbox', { name: /^Run the days only/ })).not.toBeInTheDocument()
    expect(
      screen.getByText(
        'Both queues a seconds run and a minutes run of this version over this range, each on its own data only, and opens them together in Compare, which names the days only one holds.',
      ),
    ).toBeInTheDocument()
  })

  it('says the candle days of a seconds run fill at the next bar\'s open, under their own heading', async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' }))
    const candles = within(screen.getByRole('group', { name: 'On minute candles: the days only the candles hold' }))
    expect(candles.getByText(/^On these days a stop, a target or a trail .* fills at its level .* that is the next bar's open \(next_bar_open\)\. There is no delay\.$/)).toBeInTheDocument()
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

  it("asks the delta with ours first and chosen, and FYERS' own second", async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    const delta = screen.getByLabelText('Delta')
    expect(delta).toHaveValue('black76')
    expect(within(delta).getAllByRole('option').map((option) => option.textContent)).toEqual([
      'Ours (Black-76 on each close)',
      "FYERS' own (2 decimals; ours in the gaps)",
    ])
    await userEvent.selectOptions(delta, 'fyers')
    expect(delta).toHaveValue('fyers')
    expect(screen.getByText('The first four are not chosen for you.')).toBeInTheDocument()
  })

  it("asks beside the delta whose IV is kept at each entry, ours chosen, and warns beside FYERS' alone", async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    const kept = screen.getByLabelText('IV kept at each entry')
    expect(kept).toHaveValue('own')
    expect(within(kept).getAllByRole('option').map((option) => option.textContent)).toEqual([
      'Ours, at the moment of the entry',
      "FYERS' own, of the last closed minute",
    ])
    const warning = () => screen.queryByText(/so the volatility sold reads too low in the results of those days/)
    await userEvent.selectOptions(screen.getByLabelText('IV form'), 'fyers')
    expect(warning()).toBeNull()
    await userEvent.selectOptions(screen.getByLabelText('IV form'), 'black76')
    await userEvent.selectOptions(kept, 'fyers')
    expect(warning()).toBeVisible()
    expect(screen.queryByText(/and a rule on atm_iv reads it as it is/)).toBeNull()
  })

  it('says of every candle setting what it changes', async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    const changes = (name: string) => screen.getByText(name, { selector: 'dt' }).nextElementSibling?.textContent
    expect(changes('Bar timeframe')).toContain('on longer bars the strategy looks at the market less often')
    expect(changes('Candle path')).toContain('on low first a call meets its low first, a put its high')
    expect(changes('Candle slippage')).toContain('then rounded to the next tick against you. A sale never goes below one tick, 5 paise on an index option.')
    expect(changes('IV form')).toContain('how often an entry rule is looked at')
    expect(changes('Delta')).toContain('a stop or target by delta')
    expect(changes('IV kept at each entry')).toContain('No trade, fill or profit changes with it.')
    const forms = within(screen.getByLabelText('IV form')).getAllByRole('option')
    expect(forms.map((option) => option.textContent)).toEqual([
      'choose one',
      "FYERS' own IV at each close; entry rules looked at once a bar",
      'Ours at each close; entry rules looked at once a bar',
      'Ours at the open, both extremes and the close; entry rules looked at each time',
    ])
  })

  it("warns beside FYERS' IV, and beside no other, that it is too low on the expiry days before 2025", async () => {
    render(<Form offer={BOTH_HELD} />)
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    const warning = () => screen.queryByText(/On expiry days before 2025 FYERS' IV is far too low, the more so the later in the day/)
    const iv = screen.getByLabelText('IV form')
    for (const own of ['', 'black76', 'black76_frames']) {
      await userEvent.selectOptions(iv, own)
      expect(warning()).toBeNull()
    }
    await userEvent.selectOptions(iv, 'fyers')
    expect(warning()).toBeVisible()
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
