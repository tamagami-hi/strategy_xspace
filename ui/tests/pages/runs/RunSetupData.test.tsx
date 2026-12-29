import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { Catalogue } from '../../../src/api/types'
import { CATALOGUE } from '../../builder/catalogue'
import { changes, json } from '../admin/serve'
import { renderAt } from '../../support/routed'
import { OPTION_LEG, RANGE, SETUP, strategyRoutes } from './setupFixtures'

const WITH_MINUTES: Catalogue = {
  ...CATALOGUE,
  underlyings: CATALOGUE.underlyings.map((entry) =>
    entry.name === 'NIFTY' ? { ...entry, sources: ['seconds', 'minutes'], minute_instruments: ['options'] } : entry,
  ),
}

const SPEC = {
  underlying: { type: 'index', name: 'NIFTY' },
  strategy_type: { type: 'intraday' },
  legs: [OPTION_LEG],
  parameters: {},
  filters: { dte: null, weekdays: null, vix: null, excluded_dates: null },
  slippage: { pct_of_premium: null },
}

const SPIKE = 'spike() counts one-minute candles'

function routes(oneMinuteOnly: string | null = null) {
  return {
    ...strategyRoutes(),
    'GET /api/v1/strategies/s1/versions/1': json({ version: 1, spec: SPEC, one_minute_only: oneMinuteOnly }),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(WITH_MINUTES),
  }
}

async function chooseCandles(timeframe = '5m') {
  await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), timeframe)
  await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'adverse')
  await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '25')
  await userEvent.selectOptions(screen.getByLabelText('IV form'), 'fyers')
}

const CANDLE_RUN = {
  data_mode: 'ohlc',
  bar_timeframe: '5m',
  fill_model: 'next_bar_open',
  fill_delay_seconds: null,
  candles: { path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own' },
}

const FIRST = (prefer: string) => ({
  data_mode: 'hybrid',
  bar_timeframe: '5m',
  fill_model: 'next_touch',
  fill_delay_seconds: 1,
  candles: { path: 'adverse', slippage_paise: 25, iv: 'fyers', delta: 'black76', entry_iv: 'own', prefer },
})

describe('the data a run reads', () => {
  it('starts a minutes run only once every candle field is chosen, and sends the minutes first when asked to run the archive\'s days too', async () => {
    const { sent, router } = renderAt(SETUP, {
      ...routes(),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    await userEvent.click(await screen.findByRole('radio', { name: 'Minutes: FYERS candles' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Run the days only the archive holds too, per second' }))
    const start = screen.getByRole('button', { name: 'Start' })
    expect(start).toBeDisabled()
    await chooseCandles()
    expect(start).toBeEnabled()
    await userEvent.click(start)
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)).toEqual([
      expect.objectContaining({
        path: '/api/v1/runs',
        body: expect.objectContaining({ name: 'straddle, 2026-10-19 to 2026-10-28', ...FIRST('minutes') }),
      }),
    ])
  })

  it('runs seconds first, with the candles on the days only they hold once asked and their fields are chosen', async () => {
    const posted = {
      ...routes(),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    }
    const { sent, router } = renderAt(SETUP, posted)
    expect(await screen.findByRole('radio', { name: 'Seconds: the archive, per second' })).toBeChecked()
    const start = screen.getByRole('button', { name: 'Start' })
    expect(start).toBeEnabled()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' }))
    expect(start).toBeDisabled()
    await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'adverse')
    expect(start).toBeDisabled()
    await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '5m')
    await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '25')
    await userEvent.selectOptions(screen.getByLabelText('IV form'), 'fyers')
    expect(start).toBeEnabled()
    await userEvent.click(start)
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(changes(sent)).toEqual([expect.objectContaining({ path: '/api/v1/runs', body: expect.objectContaining(FIRST('seconds')) })])
  })

  it.each([
    ['Seconds: the archive, per second', 'Run the days only the candles hold too, on minute candles', { data_mode: 'per_second', bar_timeframe: null }],
    ['Minutes: FYERS candles', 'Run the days only the archive holds too, per second', CANDLE_RUN],
  ])('sends %s on its own data alone where the range holds both and its box is left unticked (PRJ-25)', async (choice, box, body) => {
    const { sent } = renderAt(SETUP, {
      ...routes(),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    await userEvent.click(await screen.findByRole('radio', { name: choice }))
    expect(screen.getByRole('checkbox', { name: box })).not.toBeChecked()
    if (body === CANDLE_RUN) {
      await chooseCandles()
    }
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject(body)
    expect((changes(sent)[0].body as { candles?: object }).candles ?? {}).not.toHaveProperty('prefer')
  })

  it('says under the box what it does, unticked and ticked, for each type', async () => {
    renderAt(SETUP, routes())
    await userEvent.click(await screen.findByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' }))
    expect(
      screen.getByText('Ticked: the days the archive lacks run on minute candles, with the candle settings below, and every other day reads seconds.'),
    ).toBeInTheDocument()
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    expect(
      screen.getByText(
        'Not ticked: the run reads minute candles alone. The days only the archive holds are left out, and the result names them.',
      ),
    ).toBeInTheDocument()
  })

  it('never carries a ticked box over to the other type, whose box is another choice (PRJ-25)', async () => {
    renderAt(SETUP, routes())
    await userEvent.click(await screen.findByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' }))
    await userEvent.click(screen.getByRole('radio', { name: 'Minutes: FYERS candles' }))
    expect(screen.getByRole('checkbox', { name: 'Run the days only the archive holds too, per second' })).not.toBeChecked()
    await userEvent.click(screen.getByRole('radio', { name: 'Seconds: the archive, per second' }))
    expect(screen.getByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' })).not.toBeChecked()
  })

  it('offers a strategy that counts minutes 1m alone, in the words the server gives', async () => {
    renderAt(SETUP, routes(SPIKE))
    await userEvent.click(await screen.findByRole('radio', { name: 'Minutes: FYERS candles' }))
    expect(screen.getByRole('option', { name: '1m' })).toBeInTheDocument()
    expect(screen.queryByRole('option', { name: '5m' })).not.toBeInTheDocument()
    expect(
      screen.getByText(`3m to 60m are not offered: ${SPIKE}, which a 3m to 60m ohlc run does not walk`),
    ).toBeInTheDocument()
  })

  it('queues both runs together and opens them in Compare', async () => {
    const { sent, router } = renderAt(SETUP, {
      ...routes(),
      'POST /api/v1/runs/pair': json(
        {
          runs: [
            { run_id: 'r1', job_id: 'j1', position_in_queue: 0 },
            { run_id: 'r2', job_id: 'j2', position_in_queue: 1 },
          ],
          starts_after_ts: null,
        },
        202,
      ),
    })
    await userEvent.click(await screen.findByRole('radio', { name: 'Both, side by side' }))
    expect(screen.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
    await chooseCandles()
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/compare'))
    expect(router.state.location.search).toEqual({ runs: 'r1,r2' })
    const posted = changes(sent)
    expect(posted[0]?.path).toBe('/api/v1/runs/pair')
    expect(posted[0]?.body).toEqual({
      runs: [
        expect.objectContaining({
          name: 'straddle, 2026-10-19 to 2026-10-28, per second',
          data_mode: 'per_second',
          fill_model: 'next_touch',
          fill_delay_seconds: 1,
        }),
        expect.objectContaining({ name: 'straddle, 2026-10-19 to 2026-10-28, 5m candles', ...CANDLE_RUN }),
      ],
    })
  })

  it('takes minutes as the only choice where the range holds no seconds', async () => {
    const minutesOnly: Catalogue = {
      ...WITH_MINUTES,
      underlyings: WITH_MINUTES.underlyings.map((entry) =>
        entry.name === 'NIFTY'
          ? {
              ...entry,
              backtestable: false,
              instruments: entry.instruments.map((each) => ({ ...each, backtestable: false })),
              reasons: [{ code: 'no_days', instrument: 'options', message: 'the archive holds no options day of NIFTY' }],
            }
          : entry,
      ),
    }
    renderAt(SETUP, { ...routes(), [`GET /api/v1/market/underlyings${RANGE}`]: json(minutesOnly) })
    expect(await screen.findByRole('radio', { name: 'Minutes: FYERS candles' })).toBeChecked()
    expect(screen.getByRole('radio', { name: 'Seconds: the archive, per second: the archive cannot back this range' })).toBeDisabled()
    expect(screen.queryByText('the archive holds no options day of NIFTY')).not.toBeInTheDocument()
    expect(screen.getByLabelText('Bar timeframe')).toBeInTheDocument()
  })
})
