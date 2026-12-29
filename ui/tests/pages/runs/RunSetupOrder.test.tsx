import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { Catalogue } from '../../../src/api/types'
import { CATALOGUE } from '../../builder/catalogue'
import { changes, json } from '../admin/serve'
import { renderAt } from '../../support/routed'
import { RANGE, SETUP, strategyRoutes } from './setupFixtures'

const BOTH_HELD: Catalogue = {
  ...CATALOGUE,
  underlyings: CATALOGUE.underlyings.map((entry) =>
    entry.name === 'NIFTY' ? { ...entry, sources: ['seconds', 'minutes'], minute_instruments: ['options'] } : entry,
  ),
}

const CANDLE_DAYS = {
  source: 'index:NIFTY',
  timeframe: '1m',
  step_seconds: 60,
  days: [{ date: '2026-10-19' }, { date: '2026-10-20' }, { date: '2026-10-21' }, { date: '2026-11-02' }],
  skipped: { partial: 0, misnamed: 0, wrong_year: 0 },
  unreadable: [],
  reason: null,
}

const QUEUED = { run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }

function routes() {
  return {
    ...strategyRoutes(),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(BOTH_HELD),
    'GET /api/v1/market/candle-days?source=index:NIFTY': json(CANDLE_DAYS),
    'POST /api/v1/runs': json(QUEUED, 202),
  }
}

const SECONDS = 'Seconds: the archive, per second'
const MINUTES = 'Minutes: FYERS candles'
const BOTH = 'Both, side by side'

async function chooseCandles() {
  await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '5m')
  await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'adverse')
  await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '25')
  await userEvent.selectOptions(screen.getByLabelText('IV form'), 'fyers')
}

function sectionTitles() {
  const index = screen.getByRole('navigation', { name: 'Sections' })
  return within(index)
    .getAllByRole('button')
    .map((button) => button.textContent?.replace(/^[✓×!]/, ''))
}

describe('run setup asks the data type first', () => {
  it('puts the data before the range, in the page and in its index', async () => {
    renderAt(SETUP, routes())
    expect(await screen.findByRole('radio', { name: SECONDS })).toBeChecked()
    const form = screen.getByRole('region', { name: 'Run setup' })
    const legends = [...form.querySelectorAll('fieldset > legend')].map((legend) => legend.textContent)
    expect(legends.slice(0, 4)).toEqual(['The data', 'The range', 'Per second', 'The run'])
    expect(sectionTitles().slice(0, 4)).toEqual(['The data', 'The range', 'Per second', 'The run'])
  })

  it("shows Seconds the archive's facts, the untrusted days and the fill, and no candle field", async () => {
    const { sent, router } = renderAt(SETUP, routes())
    const seconds = await screen.findByRole('group', { name: 'Per second' })
    expect(within(seconds).getByText('NIFTY options: 7 days in the range, 7 with a trusted axis')).toBeInTheDocument()
    expect(within(seconds).getByRole('radiogroup', { name: 'Fill model' })).toBeInTheDocument()
    expect(within(seconds).getByLabelText('Fill delay, seconds')).toHaveValue(1)
    expect(screen.queryByLabelText('Bar timeframe')).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Candle path')).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: /minute candles/ })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    const body = changes(sent)[0]?.body as Record<string, unknown>
    expect(body).toMatchObject({ data_mode: 'per_second', fill_model: 'next_touch', fill_delay_seconds: 1, bar_timeframe: null })
    expect(body).not.toHaveProperty('candles')
  })

  it("shows Minutes the candles' days and fields, and neither shows nor sends a fill model or delay", async () => {
    const { sent, router } = renderAt(SETUP, routes())
    await userEvent.click(await screen.findByRole('radio', { name: MINUTES }))
    const minutes = screen.getByRole('group', { name: 'On minute candles' })
    expect(within(minutes).getByText('NIFTY: 3 days of minute candles in this range')).toBeInTheDocument()
    expect(within(minutes).getByText(/^In a minutes run a stop, a target or a trail .* fills at its level .* that is the next bar's open \(next_bar_open\)\. There is no delay\.$/)).toBeInTheDocument()
    expect(screen.queryByRole('radiogroup', { name: 'Fill model' })).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Fill delay, seconds')).not.toBeInTheDocument()
    expect(screen.queryByText(/7 with a trusted axis/)).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: /^Per second/ })).not.toBeInTheDocument()
    await chooseCandles()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)[0]?.body).toMatchObject({
      data_mode: 'ohlc',
      bar_timeframe: '5m',
      fill_model: 'next_bar_open',
      fill_delay_seconds: null,
      include_untrusted_days: false,
      candles: { path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own' },
    })
  })

  it('heads each group of Both by the days it applies to', async () => {
    renderAt(SETUP, routes())
    await userEvent.click(await screen.findByRole('radio', { name: BOTH }))
    const seconds = screen.getByRole('group', { name: 'The seconds run: the days the archive holds' })
    const minutes = screen.getByRole('group', { name: 'The minutes run: the days the candles hold' })
    expect(within(seconds).getByRole('radiogroup', { name: 'Fill model' })).toBeInTheDocument()
    expect(within(seconds).queryByLabelText('Bar timeframe')).not.toBeInTheDocument()
    expect(within(minutes).getByLabelText('Bar timeframe')).toBeInTheDocument()
    expect(within(minutes).queryByLabelText('Fill delay, seconds')).not.toBeInTheDocument()
    expect(sectionTitles().slice(2, 4)).toEqual([
      'The seconds run: the days the archive holds',
      'The minutes run: the days the candles hold',
    ])
  })

  it('keeps what was entered for one type while another is chosen', async () => {
    renderAt(SETUP, routes())
    const delay = await screen.findByLabelText('Fill delay, seconds')
    await userEvent.clear(delay)
    await userEvent.type(delay, '3')
    await userEvent.click(screen.getByRole('radio', { name: MINUTES }))
    await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'low_first')
    await userEvent.click(screen.getByRole('radio', { name: SECONDS }))
    expect(screen.getByLabelText('Fill delay, seconds')).toHaveValue(3)
    await userEvent.click(screen.getByRole('radio', { name: MINUTES }))
    expect(screen.getByLabelText('Candle path')).toHaveValue('low_first')
  })

  it("runs the days only the candles hold on candles only when asked, under their own heading", async () => {
    const { sent, router } = renderAt(SETUP, routes())
    const also = await screen.findByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' })
    expect(also).not.toBeChecked()
    await userEvent.click(also)
    expect(screen.getByRole('group', { name: 'Per second: the days the archive holds' })).toBeInTheDocument()
    const candles = screen.getByRole('group', { name: 'On minute candles: the days only the candles hold' })
    expect(within(candles).queryByText(/minutes run fills/)).not.toBeInTheDocument()
    const start = screen.getByRole('button', { name: 'Start' })
    expect(start).toBeDisabled()
    await chooseCandles()
    await userEvent.click(start)
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)[0]?.body).toMatchObject({
      data_mode: 'hybrid',
      fill_model: 'next_touch',
      candles: { path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own', prefer: 'seconds' },
    })
  })

  it('runs the days only the archive holds per second only when asked, under their own heading', async () => {
    const { sent, router } = renderAt(SETUP, routes())
    await userEvent.click(await screen.findByRole('radio', { name: MINUTES }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Run the days only the archive holds too, per second' }))
    expect(screen.getByRole('group', { name: 'On minute candles: the days the candles hold' })).toBeInTheDocument()
    const seconds = screen.getByRole('group', { name: 'Per second: the days only the archive holds' })
    expect(within(seconds).getByRole('radiogroup', { name: 'Fill model' })).toBeInTheDocument()
    expect(sectionTitles().slice(2, 4)).toEqual([
      'On minute candles: the days the candles hold',
      'Per second: the days only the archive holds',
    ])
    await chooseCandles()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)[0]?.body).toMatchObject({
      data_mode: 'hybrid',
      fill_model: 'next_touch',
      fill_delay_seconds: 1,
      candles: { prefer: 'minutes' },
    })
  })
})
