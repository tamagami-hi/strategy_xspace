import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { CandleDays } from '../../../src/api/types/market'
import { CATALOGUE } from '../../builder/catalogue'
import { CLOSED, renderAt, signedIn } from '../../support/routed'
import { changes, held, json, serve } from '../admin/serve'
import { PARAMETERS } from '../sweeps/fixtures'
import { SETUP, strategyRoutes } from './setupFixtures'

const CANDLE_DAYS = 'GET /api/v1/market/candle-days?source=index:NIFTY'
const LAST = '2026-12-23'
const EVERYTHING = `?from=2019-02-15&to=${LAST}`
const ARCHIVE = '?from=2026-10-19&to=2026-10-28'
const DATES = ['2018-10-10', '2019-02-15', '2020-01-02', '2023-01-02', '2024-01-02', '2026-10-19', LAST]
const HELD: CandleDays = {
  source: 'index:NIFTY',
  timeframe: '1MIN',
  step_seconds: 60,
  days: DATES.map((date) => ({ date, spot: true, chain: true })),
  skipped: { partial: 0, misnamed: 0, wrong_year: 0 },
  unreadable: [],
  reason: null,
}
const BOTH = {
  ...CATALOGUE,
  underlyings: CATALOGUE.underlyings.map((entry) =>
    entry.name === 'NIFTY' ? { ...entry, sources: ['seconds', 'minutes'], minute_instruments: ['options'] } : entry,
  ),
}
const at = (from: string, to: string) => ({ [`GET /api/v1/market/underlyings?from=${from}&to=${to}`]: json(BOTH) })
const ROUTES = {
  ...strategyRoutes({ parameters: PARAMETERS }),
  'GET /api/v1/market/underlyings': json(BOTH),
  [`GET /api/v1/market/underlyings${ARCHIVE}`]: json(BOTH),
  [`GET /api/v1/market/underlyings${EVERYTHING}`]: json(BOTH),
  ...at('2024-01-01', '2024-12-31'),
  ...at('2023-01-01', '2024-12-31'),
  ...at('2018-11-05', LAST),
  ...at('2018-11-05', '2024-06-28'),
  [CANDLE_DAYS]: json(HELD),
  'GET /api/v1/sweeps?strategy_id=s1&limit=1': json({ items: [], next_cursor: null, total: 0 }),
}
const MINUTES = 'Minutes: FYERS candles'

const dates = () => [screen.getByLabelText('From'), screen.getByLabelText('To')].map((field) => (field as HTMLInputElement).value)
const years = () => within(screen.getByRole('group', { name: 'Years' }))
const pressed = () => years().getAllByRole('button').map((button) => [button.textContent?.replace(/^[✓–]/, ''), button.getAttribute('aria-pressed')])
const pick = (name: string) => userEvent.click(years().getByRole('button', { name }))

async function onMinutes(path = SETUP, routes = {}) {
  const rendered = renderAt(path, { ...ROUTES, ...routes })
  await userEvent.click(await screen.findByRole('radio', { name: MINUTES }))
  return rendered
}

async function candleFields() {
  await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '1m')
  await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'adverse')
  await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '0')
  await userEvent.selectOptions(screen.getByLabelText('IV form'), 'fyers')
}

describe('run setup: the years', () => {
  it('starts on seconds at the first day of the archive, reading no candle day for it', async () => {
    const { sent } = renderAt(SETUP, ROUTES)
    expect(await screen.findByText('Starts 2026-10-19, the first day of seconds data.')).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
    expect(pressed()).toEqual([['All', 'true'], ['2026', 'true']])
    expect(sent.some((each) => each.path.includes('candle-days'))).toBe(false)
  })

  it('moves to the weekly start on minutes and back on seconds while the dates are untouched', async () => {
    await onMinutes()
    expect(await screen.findByText("Starts 2019-02-15, where NIFTY's weekly expiries begin.")).toBeInTheDocument()
    expect(dates()).toEqual(['2019-02-15', LAST])
    expect(pressed()).toEqual(['All', '2019', '2020', '2023', '2024', '2026'].map((name) => [name, 'true']))
    await userEvent.click(screen.getByRole('radio', { name: 'Seconds: the archive, per second' }))
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
  })

  it("chooses minutes at once where no candle lies in the archive's own days", async () => {
    const reading = held()
    await onMinutes(SETUP, { [`GET /api/v1/market/underlyings${ARCHIVE}`]: json(CATALOGUE), [CANDLE_DAYS]: reading.route })
    expect(screen.getByRole('radio', { name: MINUTES })).toBeChecked()
    reading.answer(HELD)
    await waitFor(() => expect(dates()).toEqual(['2019-02-15', LAST]))
    expect(screen.getByRole('radio', { name: MINUTES })).toBeChecked()
  })

  it('fills, stretches and narrows by a click, and All goes back to the default', async () => {
    await onMinutes()
    await screen.findByText(/^Starts 2019-02-15/)
    await pick('2024')
    expect(dates()).toEqual(['2024-01-01', '2024-12-31'])
    expect(pressed()).toEqual([['All', 'false'], ['2019', 'false'], ['2020', 'false'], ['2023', 'false'], ['2024', 'true'], ['2026', 'false']])
    expect(screen.getByText('Your own dates: the test uses exactly these.')).toBeInTheDocument()
    await pick('2023')
    expect(dates()).toEqual(['2023-01-01', '2024-12-31'])
    await pick('2024')
    expect(dates()).toEqual(['2024-01-01', '2024-12-31'])
    await pick('All')
    expect(dates()).toEqual(['2019-02-15', LAST])
    expect(screen.getByText(/^Starts 2019-02-15/)).toBeInTheDocument()
  })

  it('runs over exactly the dates typed, earlier ones than the weekly start too, and keeps them through a change of data', async () => {
    const { sent } = await onMinutes(SETUP, {
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
    })
    await screen.findByText(/^Starts 2019-02-15/)
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2018-11-05' } })
    fireEvent.change(screen.getByLabelText('To'), { target: { value: '2024-06-28' } })
    expect(screen.getByText(/^Your own dates, from before 2019-02-15, where NIFTY's weekly expiries begin/)).toBeInTheDocument()
    expect(pressed().slice(3)).toEqual([['2023', 'true'], ['2024', 'mixed'], ['2026', 'false']])
    await userEvent.click(await screen.findByRole('radio', { name: 'Seconds: the archive, per second' }))
    expect(dates()).toEqual(['2018-11-05', '2024-06-28'])
    await userEvent.click(screen.getByRole('radio', { name: MINUTES }))
    await candleFields()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    expect(changes(sent)).toEqual([])
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ date_from: '2018-11-05', date_to: '2024-06-28', data_mode: 'ohlc' })
  })

  it('keeps the room of the years and cannot start until the days held are read', async () => {
    const reading = held()
    await onMinutes(SETUP, { [CANDLE_DAYS]: reading.route })
    await candleFields()
    expect(years().getByText('Reading the days held…')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    expect(screen.queryByRole('list', { name: 'Why the range cannot be backtested' })).not.toBeInTheDocument()
    reading.answer(HELD)
    expect(await years().findByRole('button', { name: '2019' })).toBeInTheDocument()
    expect(dates()).toEqual(['2019-02-15', LAST])
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
  })

  it("keeps the archive's days for an underlying with no start set, and offers its candles' years", async () => {
    const source = 'index:BANKNIFTY'
    const catalogue = { ...BOTH, underlyings: BOTH.underlyings.map((entry) => (entry.name === 'NIFTY' ? { ...entry, name: 'BANKNIFTY' } : entry)) }
    await onMinutes(SETUP, {
      ...strategyRoutes({ underlying: { type: 'index', name: 'BANKNIFTY' } }),
      'GET /api/v1/market/underlyings': json(catalogue),
      [`GET /api/v1/market/underlyings${ARCHIVE}`]: json(catalogue),
      [`GET /api/v1/market/candle-days?source=${source}`]: json({ ...HELD, source }),
    })
    expect(await screen.findByText(/no start is set for BANKNIFTY on minute candles/)).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
    await pick('All')
    expect(dates()).toEqual(['2018-10-10', LAST])
  })
})

describe('sweep setup: the years', () => {
  it('starts a walk-forward over the years clicked, its windows still checked', async () => {
    const { sent } = await onMinutes('/sweeps/new?strategy=s1&version=1', {
      'POST /api/v1/sweeps/walk-forward': json({ sweep_id: 'w1', trials_total: 18, job_id: 'j1', starts_after_ts: null }, 202),
    })
    expect(await screen.findByText("Starts 2019-02-15, where NIFTY's weekly expiries begin.")).toBeInTheDocument()
    await candleFields()
    await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Walk-forward' }))
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
    await userEvent.type(screen.getByLabelText('In-sample days'), '120')
    await userEvent.type(screen.getByLabelText('Out-of-sample days'), '20')
    await userEvent.type(screen.getByLabelText('Step days'), '20')
    await userEvent.click(screen.getByRole('radio', { name: 'rolling' }))
    await pick('2024')
    await pick('2023')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ date_from: '2023-01-01', date_to: '2024-12-31' })
  })
})

const PAGES = [SETUP, '/sweeps/new?strategy=s1&version=1'] as const
const SECONDS = 'Seconds: the archive, per second'

describe('dates typed before the days held are read', () => {
  it.each(PAGES)('keep the side not typed open until then, at %s', async (path) => {
    const reading = held()
    await onMinutes(path, { [CANDLE_DAYS]: reading.route })
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2018-11-05' } })
    expect(dates()).toEqual(['2018-11-05', ''])
    expect(screen.queryByText('Choose the first and the last day')).not.toBeInTheDocument()
    reading.answer(HELD)
    await waitFor(() => expect(dates()).toEqual(['2018-11-05', LAST]))
    await userEvent.click(await screen.findByRole('radio', { name: SECONDS }))
    expect(dates()).toEqual(['2018-11-05', LAST])
  })

  it('keep both sides when both are typed, and the start open when only the end is', async () => {
    const reading = held()
    await onMinutes(SETUP, { [CANDLE_DAYS]: reading.route })
    fireEvent.change(screen.getByLabelText('To'), { target: { value: '2024-06-28' } })
    expect(dates()).toEqual(['', '2024-06-28'])
    reading.answer(HELD)
    await waitFor(() => expect(dates()).toEqual(['2019-02-15', '2024-06-28']))
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2018-11-05' } })
    expect(dates()).toEqual(['2018-11-05', '2024-06-28'])
  })

  it('fill the open side where the archive holds no day of the underlying at all', async () => {
    const reading = held()
    const alone = {
      ...BOTH,
      underlyings: BOTH.underlyings.map((entry) => (entry.name === 'NIFTY' ? { ...entry, instruments: [], sources: ['minutes'] } : entry)),
    }
    renderAt(SETUP, { ...ROUTES, 'GET /api/v1/market/underlyings': json(alone), [CANDLE_DAYS]: reading.route })
    fireEvent.change(await screen.findByLabelText('From'), { target: { value: '2018-11-05' } })
    reading.answer(HELD)
    await waitFor(() => expect(dates()).toEqual(['2018-11-05', LAST]))
  })
})

describe('the dates and the years beside them', () => {
  it('come from one reading of the days where the catalogue refuses the data asked for over them', async () => {
    await onMinutes(SETUP, { [`GET /api/v1/market/underlyings${EVERYTHING}`]: json(CATALOGUE) })
    await waitFor(() => expect(screen.getByRole('radio', { name: SECONDS })).toBeChecked())
    expect(dates()).toEqual(['2019-02-15', LAST])
    expect(pressed()).toEqual(['All', '2019', '2020', '2023', '2024', '2026'].map((name) => [name, 'true']))
  })

  it('stay on the data shown when typed dates leave the data chosen first without a day', async () => {
    const minutesOnly = {
      ...BOTH,
      underlyings: BOTH.underlyings.map((entry) =>
        entry.name === 'NIFTY' ? { ...entry, instruments: entry.instruments.map((each) => ({ ...each, days: 0, backtestable: false })) } : entry,
      ),
    }
    renderAt(SETUP, {
      ...ROUTES,
      ...['2019-10-28', '2019-06-28'].reduce((routes, to) => ({ ...routes, [`GET /api/v1/market/underlyings?from=2019-03-01&to=${to}`]: json(minutesOnly) }), {}),
    })
    fireEvent.change(await screen.findByLabelText('From'), { target: { value: '2019-03-01' } })
    fireEvent.change(screen.getByLabelText('To'), { target: { value: '2019-06-28' } })
    await waitFor(() => expect(screen.getByRole('radio', { name: MINUTES })).toBeChecked())
    await waitFor(() => expect(pressed().slice(0, 3)).toEqual([['All', 'false'], ['2019', 'mixed'], ['2020', 'false']]))
    await pick('All')
    expect(screen.getByRole('radio', { name: MINUTES })).toBeChecked()
    expect(dates()).toEqual(['2019-02-15', LAST])
    await userEvent.click(screen.getByRole('radio', { name: SECONDS }))
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
  })
})

describe('the dates kept', () => {
  it('stay with the underlying they were chosen for when the latest version moves to another', async () => {
    const latest = (version: number) => json({ id: 's1', name: 'straddle', latest_version: version, versions: [] })
    const sensex = { ...BOTH, underlyings: BOTH.underlyings.map((entry) => (entry.name === 'NIFTY' ? { ...entry, name: 'SENSEX' } : entry)) }
    const { router, client } = renderAt('/runs/new?strategy=s1', ROUTES)
    fireEvent.change(await screen.findByLabelText('From'), { target: { value: '2026-10-20' } })
    expect(dates()).toEqual(['2026-10-20', '2026-10-28'])
    await act(() => router.navigate({ to: '/runs' }))
    client.clear()
    serve({
      'GET /api/v1/auth/me': signedIn(),
      'GET /api/v1/market/status': json(CLOSED),
      'GET /api/v1/brokerage-plans': json({ items: [] }),
      ...ROUTES,
      'GET /api/v1/strategies/s1': latest(2),
      'GET /api/v1/strategies/s1/versions/2': strategyRoutes({ underlying: { type: 'index', name: 'SENSEX' } })['GET /api/v1/strategies/s1/versions/1'],
      'GET /api/v1/market/underlyings': json(sensex),
      [`GET /api/v1/market/underlyings${ARCHIVE}`]: json(sensex),
    })
    await act(() => router.navigate({ to: '/runs/new', search: { strategy: 's1' } }))
    expect(await screen.findByText('Starts 2026-10-19, the first day of seconds data.')).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
  })
})
