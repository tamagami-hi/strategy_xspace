import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { fireEvent } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../../src/builder/draft'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt, signedIn } from '../../support/routed'
import { changes, held, json } from '../admin/serve'

const STRATEGY = '/api/v1/strategies/s1'
const DETAIL = {
  id: 's1',
  name: 'the straddle',
  description: null,
  latest_version: 2,
  archived: false,
  created_ts: 0,
  updated_ts: 0,
  versions: [
    { version: 1, created_ts: 0 },
    { version: 2, created_ts: 0 },
  ],
  copied_from: null,
}
const LOCKED = {
  holdout_id: 'h1',
  from_date: '2026-10-01',
  to_date: '2026-10-28',
  locked_ts: Date.UTC(2026, 9, 29),
  spent_ts: null,
  spent_run_id: null,
}
const HELD = '?from=2026-10-01&to=2026-10-28'
const ROUTES = {
  'GET /api/v1/market/underlyings': json(CATALOGUE),
  [`GET ${STRATEGY}`]: json(DETAIL),
  [`GET ${STRATEGY}/versions/1`]: json({ version: 1, spec: toDocument(straddle()), schema_version: 1, created_ts: 0 }),
  [`GET ${STRATEGY}/versions/2`]: json({ version: 2, spec: toDocument(straddle()), schema_version: 1, created_ts: 0 }),
  [`GET /api/v1/market/underlyings${HELD}`]: json(CATALOGUE),
}

async function opened(routes = {}) {
  const rendered = renderAt('/strategies/s1', { 'GET /api/v1/auth/me': signedIn('user'), ...ROUTES, ...routes })
  await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
  const panel = await screen.findByRole('group', { name: 'Hold-out' })
  await within(panel).findByRole('button', { name: /hold-out/ })
  return { ...rendered, panel: within(panel) }
}

type Panel = Awaited<ReturnType<typeof opened>>['panel']

function heldBy(sources: string[], backtestable: boolean) {
  return {
    ...CATALOGUE,
    underlyings: CATALOGUE.underlyings.map((entry) =>
      entry.name === 'NIFTY'
        ? {
            ...entry,
            sources,
            minute_instruments: ['options'],
            ...(backtestable ? {} : { backtestable: false, instruments: entry.instruments.map((each) => ({ ...each, backtestable: false })) }),
          }
        : entry,
    ),
  }
}

const BOTH_HELD = heldBy(['seconds', 'minutes'], true)
const MINUTES_HELD = heldBy(['minutes'], false)

function spendRoutes(catalogue: object) {
  return {
    [`GET ${STRATEGY}/holdout`]: json(LOCKED),
    [`GET /api/v1/market/underlyings${HELD}`]: json(catalogue),
    'POST /api/v1/holdouts/h1/spend': json({ run_id: 'r9', job_id: 'j9' }, 202),
    'GET /api/v1/runs/r9': json({ error: { code: 'not_found', message: 'not found' } }, 404),
  }
}

async function chooseCandles(panel: Panel) {
  await userEvent.selectOptions(panel.getByLabelText('Bar timeframe'), '1m')
  await userEvent.selectOptions(panel.getByLabelText('Candle path'), 'low_first')
  await userEvent.type(panel.getByLabelText('Candle slippage, paise'), '10')
  await userEvent.selectOptions(panel.getByLabelText('IV form'), 'black76')
}

async function spent(panel: Panel) {
  await userEvent.click(panel.getByRole('button', { name: 'Spend the hold-out' }))
  await userEvent.click(panel.getByRole('button', { name: 'Yes, spend it' }))
}

describe('the hold-out', () => {
  it('locks chosen dates only after the warning is confirmed', async () => {
    const { sent, panel } = await opened({ [`POST ${STRATEGY}/holdout`]: json(LOCKED, 201) })
    expect(panel.getByRole('button', { name: 'Lock a hold-out' })).toBeDisabled()
    fireEvent.change(panel.getByLabelText('Hold-out from'), { target: { value: '2026-10-01' } })
    fireEvent.change(panel.getByLabelText('Hold-out to'), { target: { value: '2026-10-28' } })
    await userEvent.click(panel.getByRole('button', { name: 'Lock a hold-out' }))
    expect(changes(sent)).toEqual([])
    expect(
      panel.getByText(
        'No run, sweep or analysis of this strategy, or of any strategy of yours in its family of copies, may touch 2026-10-01 to 2026-10-28 until the hold-out is spent, once. It cannot be unlocked.',
      ),
    ).toBeInTheDocument()
    await userEvent.click(panel.getByRole('button', { name: 'Yes, lock it' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: `${STRATEGY}/holdout`,
      csrf: 'the-csrf',
      body: { from_date: '2026-10-01', to_date: '2026-10-28' },
    })
  })

  it('offers the years held for a lock, with no range chosen beforehand and no All', async () => {
    const day = (date: string) => ({ date, spot: true, chain: true })
    const { panel } = await opened({
      'GET /api/v1/market/underlyings': json(BOTH_HELD),
      'GET /api/v1/market/candle-days?source=index:NIFTY': json({
        source: 'index:NIFTY',
        timeframe: '1MIN',
        step_seconds: 60,
        days: ['2018-10-10', '2019-03-01', '2025-01-01', '2026-12-23'].map(day),
        skipped: { partial: 0, misnamed: 0, wrong_year: 0 },
        unreadable: [],
        reason: null,
      }),
    })
    const years = within(panel.getByRole('group', { name: 'Years' }))
    expect(await years.findByRole('button', { name: '2026' })).toHaveAttribute('aria-pressed', 'false')
    expect(years.getAllByRole('button').map((each) => each.textContent)).toEqual(['2019', '2025', '2026'])
    expect([panel.getByLabelText('Hold-out from'), panel.getByLabelText('Hold-out to')].map((each) => (each as HTMLInputElement).value)).toEqual(['', ''])
    expect(panel.getByRole('button', { name: 'Lock a hold-out' })).toBeDisabled()
    await userEvent.click(years.getByRole('button', { name: '2026' }))
    expect(panel.getByLabelText('Hold-out from')).toHaveValue('2026-01-01')
    expect(panel.getByLabelText('Hold-out to')).toHaveValue('2026-12-23')
    expect(panel.getByRole('button', { name: 'Lock a hold-out' })).toBeEnabled()
  })

  it('shows a locked hold-out and spends it on one run, with run fields only, once confirmed', async () => {
    const { sent, panel, router } = await opened({
      [`GET ${STRATEGY}/holdout`]: json(LOCKED),
      'POST /api/v1/holdouts/h1/spend': json({ run_id: 'r9', job_id: 'j9' }, 202),
      'GET /api/v1/runs/r9': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    expect(panel.getByText('Locked: 2026-10-01 to 2026-10-28. No run, sweep or analysis of this strategy, or of any strategy of yours in its family of copies, may touch them.')).toBeInTheDocument()
    expect(panel.queryByLabelText('Hold-out from')).not.toBeInTheDocument()
    expect(panel.queryByLabelText('From')).not.toBeInTheDocument()
    await userEvent.type(panel.getByLabelText('Run name'), 'the last look')
    await userEvent.selectOptions(panel.getByLabelText('Version'), '1')
    await userEvent.click(panel.getByRole('radio', { name: "the same second's bid or ask, optimistic" }))
    await userEvent.type(panel.getByLabelText('Capital, ₹'), '500000')
    await userEvent.click(panel.getByRole('button', { name: 'Spend the hold-out' }))
    expect(changes(sent)).toEqual([])
    expect(panel.getByText('Spend 2026-10-01 to 2026-10-28 on this one run? It cannot be undone.')).toBeInTheDocument()
    await userEvent.click(panel.getByRole('button', { name: 'Yes, spend it' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/r9'))
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: '/api/v1/holdouts/h1/spend',
        csrf: 'the-csrf',
        body: {
          strategy_version: 1,
          name: 'the last look',
          data_mode: 'per_second',
          bar_timeframe: null,
          fill_model: 'same_touch',
          fill_delay_seconds: 0,
          capital_paise: 50000000,
          brokerage_plan_id: null,
          include_untrusted_days: false,
        },
      },
    ])
  })

  it('opens the run it was spent on although the page has by then read that the hold-out is spent', async () => {
    const after = { spent: false }
    const slow = held()
    const { panel, router } = await opened({
      [`GET ${STRATEGY}`]: (body: unknown) => (after.spent ? slow.route(body) : json(DETAIL)(body)),
      [`GET ${STRATEGY}/holdout`]: () => Response.json(after.spent ? { ...LOCKED, spent_ts: Date.UTC(2026, 9, 30), spent_run_id: 'r9' } : LOCKED),
      'POST /api/v1/holdouts/h1/spend': () => {
        after.spent = true
        return Response.json({ run_id: 'r9', job_id: 'j9' }, { status: 202 })
      },
      'GET /api/v1/runs/r9': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    await spent(panel)
    expect(await panel.findByText('Spent: 2026-10-01 to 2026-10-28, once.')).toBeInTheDocument()
    slow.answer(DETAIL)
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/r9'))
  })
  it('spends with fills delayed by whole seconds, the same touch at 0, and not on a delay that is none', async () => {
    const { sent, panel } = await opened({
      [`GET ${STRATEGY}/holdout`]: json(LOCKED),
      'POST /api/v1/holdouts/h1/spend': json({ run_id: 'r9', job_id: 'j9' }, 202),
      'GET /api/v1/runs/r9': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    const delay = panel.getByLabelText('Fill delay, seconds')
    expect(delay).toHaveValue(1)
    await userEvent.clear(delay)
    await userEvent.type(delay, '0')
    expect(panel.getByRole('radio', { name: "the same second's bid or ask, optimistic" })).toBeChecked()
    fireEvent.change(delay, { target: { value: '1.5' } })
    expect(panel.getByText('The fill delay is a whole number of seconds, 0 or more')).toBeInTheDocument()
    expect(panel.getByRole('button', { name: 'Spend the hold-out' })).toBeDisabled()
    await userEvent.clear(delay)
    await userEvent.type(delay, '4')
    expect(panel.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
    await userEvent.click(panel.getByRole('button', { name: 'Spend the hold-out' }))
    await userEvent.click(panel.getByRole('button', { name: 'Yes, spend it' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ fill_model: 'next_touch', fill_delay_seconds: 4 })
  })

  it('sends no delay beside the last traded price, which has none', async () => {
    const { sent, panel } = await opened({
      [`GET ${STRATEGY}/holdout`]: json(LOCKED),
      'POST /api/v1/holdouts/h1/spend': json({ run_id: 'r9', job_id: 'j9' }, 202),
      'GET /api/v1/runs/r9': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    await userEvent.click(panel.getByRole('radio', { name: "the second's last traded price, the most optimistic" }))
    expect(panel.getByLabelText('Fill delay, seconds')).toBeDisabled()
    await userEvent.click(panel.getByRole('button', { name: 'Spend the hold-out' }))
    await userEvent.click(panel.getByRole('button', { name: 'Yes, spend it' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ fill_model: 'ltp', fill_delay_seconds: null })
  })

  it('will not spend on capital that is no amount', async () => {
    const { panel } = await opened({ [`GET ${STRATEGY}/holdout`]: json(LOCKED) })
    await userEvent.type(panel.getByLabelText('Capital, ₹'), 'lots')
    expect(panel.getByRole('button', { name: 'Spend the hold-out' })).toBeDisabled()
  })

  it("says why the spend was refused, in the catalogue's words", async () => {
    const { panel } = await opened({
      [`GET ${STRATEGY}/holdout`]: json(LOCKED),
      'POST /api/v1/holdouts/h1/spend': json(
        {
          error: {
            code: 'not_backtestable',
            message: 'the range cannot be backed',
            details: [{ code: 'no_lot_size', message: 'no index_option lot size of NIFTY applies' }],
          },
        },
        422,
      ),
    })
    await userEvent.click(panel.getByRole('button', { name: 'Spend the hold-out' }))
    await userEvent.click(panel.getByRole('button', { name: 'Yes, spend it' }))
    expect(await panel.findByRole('alert')).toHaveTextContent('no index_option lot size of NIFTY applies')
  })

  it('shows a spent hold-out and the run it went on, and offers no second spend', async () => {
    renderAt('/strategies/s1', {
      ...ROUTES,
      [`GET ${STRATEGY}/holdout`]: json({ ...LOCKED, spent_ts: Date.UTC(2026, 9, 30), spent_run_id: 'r9' }),
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
    const panel = within(await screen.findByRole('group', { name: 'Hold-out' }))
    expect(await panel.findByText('Spent: 2026-10-01 to 2026-10-28, once.')).toBeInTheDocument()
    expect(panel.getByRole('link', { name: 'The run it went on' })).toHaveAttribute('href', '/runs/r9')
    expect(panel.queryByRole('button', { name: 'Spend the hold-out' })).not.toBeInTheDocument()
  })

  it('says before sending that chosen dates overlap the spent ones, and locks the days beside them (VAL-11)', async () => {
    const { sent, panel } = await opened({
      [`GET ${STRATEGY}/holdout`]: json({ ...LOCKED, spent_ts: Date.UTC(2026, 9, 30), spent_run_id: 'r9' }),
      [`POST ${STRATEGY}/holdout`]: json({ ...LOCKED, from_date: '2026-10-29', to_date: '2026-11-05' }, 201),
    })
    const choose = (from: string, to: string) => {
      fireEvent.change(panel.getByLabelText('Hold-out from'), { target: { value: from } })
      fireEvent.change(panel.getByLabelText('Hold-out to'), { target: { value: to } })
    }
    const overlap =
      'These dates overlap the hold-out spent over 2026-10-01 to 2026-10-28. A hold-out is spent once, so its dates cannot be locked again: choose dates outside it.'
    for (const [from, to] of [
      ['2026-10-28', '2026-11-05'],
      ['2026-09-20', '2026-10-01'],
      ['2026-10-10', '2026-10-12'],
      ['2026-09-01', '2026-11-05'],
    ]) {
      choose(from, to)
      expect(panel.getByText(overlap)).toBeInTheDocument()
      expect(panel.getByRole('button', { name: 'Lock a hold-out' })).toBeDisabled()
    }
    choose('2026-10-29', '2026-11-05')
    expect(panel.queryByText(overlap)).not.toBeInTheDocument()
    await userEvent.click(panel.getByRole('button', { name: 'Lock a hold-out' }))
    await userEvent.click(panel.getByRole('button', { name: 'Yes, lock it' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ from_date: '2026-10-29', to_date: '2026-11-05' })
  })

  it("shows the server's refusal of dates an older hold-out spent, in its words (VAL-11)", async () => {
    const message = 'the hold-out from 2026-08-01 to 2026-08-28 is already spent, by the run "the last look"'
    const details = [{ holdout_id: 'h0', from_date: '2026-08-01', to_date: '2026-08-28', spent_run_id: 'r3' }]
    const { panel } = await opened({
      [`POST ${STRATEGY}/holdout`]: json({ error: { code: 'holdout_spent', message, details } }, 409),
    })
    fireEvent.change(panel.getByLabelText('Hold-out from'), { target: { value: '2026-08-10' } })
    fireEvent.change(panel.getByLabelText('Hold-out to'), { target: { value: '2026-08-20' } })
    await userEvent.click(panel.getByRole('button', { name: 'Lock a hold-out' }))
    await userEvent.click(panel.getByRole('button', { name: 'Yes, lock it' }))
    const alert = await panel.findByRole('alert')
    expect(alert).toHaveTextContent(message)
    expect(within(alert).queryAllByRole('listitem')).toHaveLength(0)
  })

  it('offers the plans to whoever spends it, from the route every user may read (ACC-6)', async () => {
    const plans = json({ items: [{ id: 7, name: 'the flat plan' }] })
    const { panel } = await opened({ [`GET ${STRATEGY}/holdout`]: json(LOCKED), 'GET /api/v1/brokerage-plans': plans })
    expect(await panel.findByRole('option', { name: 'the flat plan' })).toBeInTheDocument()
  })

  it('spends the hold-out leaving special sessions out when asked', async () => {
    const { sent, panel, router } = await opened({
      [`GET ${STRATEGY}/holdout`]: json(LOCKED),
      'POST /api/v1/holdouts/h1/spend': json({ run_id: 'r9', job_id: 'j9' }, 202),
      'GET /api/v1/runs/r9': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    await userEvent.selectOptions(panel.getByLabelText('Special sessions'), 'leave_out')
    await userEvent.click(panel.getByRole('button', { name: 'Spend the hold-out' }))
    await userEvent.click(panel.getByRole('button', { name: 'Yes, spend it' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/r9'))
    expect(changes(sent)[0].body).toMatchObject({ special_sessions: 'leave_out' })
  })

  it('spends Minutes on candles alone where both hold the dates, with no fill model, and offers no Both', async () => {
    const { sent, panel } = await opened(spendRoutes(BOTH_HELD))
    await userEvent.click(await panel.findByRole('radio', { name: 'Minutes: FYERS candles' }))
    expect(panel.queryByRole('radio', { name: /^Both/ })).not.toBeInTheDocument()
    expect(panel.queryByRole('radiogroup', { name: 'Fill model' })).not.toBeInTheDocument()
    expect(panel.getByText('One run over 2026-10-01 to 2026-10-28, on minute candles.')).toBeInTheDocument()
    await chooseCandles(panel)
    await spent(panel)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ data_mode: 'ohlc', fill_model: 'next_bar_open', fill_delay_seconds: null })
  })

  it('spends Minutes as a hybrid run, minutes first, when asked to run the archive\'s own days too', async () => {
    const { sent, panel } = await opened(spendRoutes(BOTH_HELD))
    await userEvent.click(await panel.findByRole('radio', { name: 'Minutes: FYERS candles' }))
    await userEvent.click(panel.getByRole('checkbox', { name: 'Run the days only the archive holds too, per second' }))
    const seconds = within(panel.getByRole('group', { name: 'Per second: the days only the archive holds' }))
    expect(seconds.getByRole('radiogroup', { name: 'Fill model' })).toBeInTheDocument()
    expect(
      panel.getByText('One run over 2026-10-01 to 2026-10-28, on minute candles where they hold a day, and per second on the days only the archive holds.'),
    ).toBeInTheDocument()
    expect(panel.getByRole('button', { name: 'Spend the hold-out' })).toBeDisabled()
    await chooseCandles(panel)
    await spent(panel)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({
      strategy_version: 2,
      data_mode: 'hybrid',
      bar_timeframe: '1m',
      fill_model: 'next_touch',
      fill_delay_seconds: 1,
      candles: { path: 'low_first', slippage_paise: 10, iv: 'black76', delta: 'black76', entry_iv: 'own', prefer: 'minutes' },
    })
  })

  it('spends Seconds per second, asking no candle field, where both hold the dates', async () => {
    const { sent, panel } = await opened(spendRoutes(BOTH_HELD))
    expect(await panel.findByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' })).not.toBeChecked()
    expect(panel.queryByLabelText('Bar timeframe')).not.toBeInTheDocument()
    expect(panel.getByText('One run over 2026-10-01 to 2026-10-28, per second.')).toBeInTheDocument()
    await spent(panel)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ data_mode: 'per_second', bar_timeframe: null, fill_model: 'next_touch' })
    expect(changes(sent)[0].body).not.toHaveProperty('candles')
  })

  it('spends Seconds as a hybrid run, seconds first, once asked and its candle fields are chosen', async () => {
    const { sent, panel } = await opened(spendRoutes(BOTH_HELD))
    await userEvent.click(await panel.findByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' }))
    expect(panel.getByRole('group', { name: 'On minute candles: the days only the candles hold' })).toBeInTheDocument()
    expect(panel.getByRole('button', { name: 'Spend the hold-out' })).toBeDisabled()
    await chooseCandles(panel)
    expect(
      panel.getByText('One run over 2026-10-01 to 2026-10-28, per second where the archive holds a day, and on minute candles on the days only they hold.'),
    ).toBeInTheDocument()
    await spent(panel)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({
      data_mode: 'hybrid',
      bar_timeframe: '1m',
      fill_model: 'next_touch',
      fill_delay_seconds: 1,
      candles: { path: 'low_first', slippage_paise: 10, iv: 'black76', delta: 'black76', entry_iv: 'own', prefer: 'seconds' },
    })
  })

  it('spends on minute candles alone where only the candles hold the dates', async () => {
    const { sent, panel } = await opened(spendRoutes(MINUTES_HELD))
    await userEvent.click(await panel.findByRole('radio', { name: 'Minutes: FYERS candles' }))
    expect(panel.queryByRole('radiogroup', { name: 'Fill model' })).not.toBeInTheDocument()
    expect(panel.getByText('One run over 2026-10-01 to 2026-10-28, on minute candles.')).toBeInTheDocument()
    await chooseCandles(panel)
    await spent(panel)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({
      data_mode: 'ohlc',
      bar_timeframe: '1m',
      fill_model: 'next_bar_open',
      fill_delay_seconds: null,
      candles: { path: 'low_first', slippage_paise: 10, iv: 'black76', delta: 'black76', entry_iv: 'own' },
    })
  })

  it('offers no spend where the hold-out\'s dates hold no data the strategy can read, and says why', async () => {
    const none = {
      ...CATALOGUE,
      underlyings: CATALOGUE.underlyings.map((entry) =>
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
    const { panel } = await opened({ [`GET ${STRATEGY}/holdout`]: json(LOCKED), [`GET /api/v1/market/underlyings${HELD}`]: json(none) })
    expect(
      await panel.findByRole('radio', { name: 'Seconds: the archive, per second: the archive cannot back this range' }),
    ).toBeDisabled()
    expect(panel.getByRole('radio', { name: 'Minutes: FYERS candles: no minute candles of NIFTY in this range' })).toBeDisabled()
    expect(panel.getByText('the archive holds no options day of NIFTY')).toBeInTheDocument()
    expect(panel.getByRole('button', { name: 'Spend the hold-out' })).toBeDisabled()
  })
})
