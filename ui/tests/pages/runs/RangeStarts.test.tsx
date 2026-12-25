import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { InstrumentEntry, UnderlyingEntry } from '../../../src/api/types'
import type { CandleDay, CandleDays } from '../../../src/api/types/market'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt, signedIn } from '../../support/routed'
import { changes, json } from '../admin/serve'
import { EQUITY_LEG, FUTURE_LEG, OPTION_LEG, SETUP, strategyRoutes } from './setupFixtures'

const LAST = '2026-12-02'
const ARCHIVE = { first_date: '2026-10-19', last_date: '2026-10-28', days: 7, backtestable: true, reasons: [] }
const MINUTES = 'Minutes: FYERS candles'
const SECONDS = 'Seconds: the archive, per second'
const OTHER_DAYS = 'Run the days only the candles hold too, on minute candles'
const OWN = 'Your own dates: the test uses exactly these.'

const INDEX = { type: 'index', name: 'BANKNIFTY' }
const STOCK = { type: 'stock', symbol: 'RELIANCE' }
const STRATEGY = { id: 's1', name: 'straddle', description: null, latest_version: 1, archived: false, created_ts: 0, updated_ts: 0, copied_from: null }

function day(date: string, ...held: ('chain' | 'futures' | 'spot')[]): CandleDay {
  return { date, spot: held.includes('spot'), futures: held.includes('futures'), chain: held.includes('chain') }
}

const BANKNIFTY_DAYS = [
  day('2017-10-03', 'spot', 'futures'),
  day('2018-10-09', 'spot', 'futures'),
  day('2018-10-10', 'spot', 'futures', 'chain'),
  day('2020-01-02', 'spot', 'futures', 'chain'),
  day(LAST, 'spot', 'futures', 'chain'),
]

interface World {
  underlying: { type: string; name?: string; symbol?: string }
  legs?: object[]
  days: CandleDay[]
  runsFrom?: CandleDays['runs_from']
  instruments?: (Partial<InstrumentEntry> & Pick<InstrumentEntry, 'instrument'>)[]
  over?: [string, string][]
}

function worldOf({ underlying, legs = [OPTION_LEG], days, runsFrom, instruments = [{ instrument: 'options' }], over = [] }: World) {
  const [kind, name] = [underlying.type as 'index' | 'stock', underlying.name ?? underlying.symbol ?? '']
  const entry = {
    ...CATALOGUE.underlyings[1],
    kind,
    name,
    sources: ['seconds', 'minutes'],
    minute_instruments: ['options', 'futures', 'equity'],
    instruments: instruments.map((each) => ({ source: 'the archive', ...ARCHIVE, ...each })),
  } as unknown as UnderlyingEntry
  const catalogue = json({ ...CATALOGUE, underlyings: [entry] })
  const ranges = [['2026-10-19', '2026-10-28'], ...over].map(([from, to]) => [`GET /api/v1/market/underlyings?from=${from}&to=${to}`, catalogue])
  return {
    ...strategyRoutes({ underlying, legs }),
    'GET /api/v1/market/underlyings': catalogue,
    ...Object.fromEntries(ranges),
    [`GET /api/v1/market/candle-days?source=${kind}:${name}`]: json({
      source: `${kind}:${name}`,
      timeframe: '1MIN',
      step_seconds: 60,
      days,
      skipped: { partial: 0, misnamed: 0, wrong_year: 0 },
      unreadable: [],
      reason: null,
      ...(runsFrom && { runs_from: runsFrom }),
    }),
    'GET /api/v1/sweeps?strategy_id=s1&limit=1': json({ items: [], next_cursor: null, total: 0 }),
  }
}

const dates = () => [screen.getByLabelText('From'), screen.getByLabelText('To')].map((field) => (field as HTMLInputElement).value)
const years = () =>
  within(screen.getByRole('group', { name: 'Years' }))
    .getAllByRole('button')
    .map((button) => button.textContent?.replace(/^[✓–]/, ''))

async function onMinutes(world: World, { path = SETUP, routes = {} } = {}) {
  const rendered = renderAt(path, { ...worldOf(world), ...routes })
  await userEvent.click(await screen.findByRole('radio', { name: MINUTES }))
  return rendered
}

describe("the first day of an underlying's option chain (UI-26)", () => {
  it.each([SETUP, '/sweeps/new?strategy=s1&version=1'])('starts another index there on minutes and says why, at %s', async (path) => {
    await onMinutes({ underlying: INDEX, days: BANKNIFTY_DAYS, over: [['2018-10-10', LAST]] }, { path })
    expect(await screen.findByText("Starts 2018-10-10, the first day of BANKNIFTY's option chain in minute candles.")).toBeInTheDocument()
    expect(dates()).toEqual(['2018-10-10', LAST])
    expect(years()).toEqual(['All', '2018', '2020', '2026'])
  })

  it('starts a stock on its own first day', async () => {
    const days = [day('2020-06-01', 'spot'), day('2021-03-04', 'spot', 'chain'), day(LAST, 'spot', 'chain')]
    await onMinutes({ underlying: STOCK, days, over: [['2021-03-04', LAST]] })
    expect(await screen.findByText("Starts 2021-03-04, the first day of RELIANCE's option chain in minute candles.")).toBeInTheDocument()
    expect(dates()).toEqual(['2021-03-04', LAST])
  })

  it('is the start of a strategy of futures or shares alone too, whose own days go back further', async () => {
    const days = [day('2019-01-01', 'spot'), day('2021-03-04', 'spot', 'chain'), day(LAST, 'spot', 'chain')]
    await onMinutes({ underlying: STOCK, legs: [EQUITY_LEG], days, instruments: [{ instrument: 'equity' }], over: [['2021-03-04', LAST]] })
    expect(await screen.findByText(/^Starts 2021-03-04, the first day of RELIANCE's option chain/)).toBeInTheDocument()
    expect(years()).toEqual(['All', '2021', '2026'])
  })

  it('gives way to the first day of the other files a strategy trades where they begin later', async () => {
    const days = [day('2018-10-10', 'chain'), day('2020-01-02', 'chain', 'futures'), day(LAST, 'chain', 'futures')]
    const instruments = [{ instrument: 'options' as const }, { instrument: 'futures' as const }]
    await onMinutes({ underlying: INDEX, legs: [OPTION_LEG, FUTURE_LEG], days, instruments, over: [['2020-01-02', LAST]] })
    expect(await screen.findByText('Starts 2020-01-02, the first day of minute candles.')).toBeInTheDocument()
    expect(dates()).toEqual(['2020-01-02', LAST])
  })

  it('leaves the seconds where they begin', async () => {
    renderAt(SETUP, worldOf({ underlying: INDEX, days: BANKNIFTY_DAYS }))
    expect(await screen.findByText('Starts 2026-10-19, the first day of seconds data.')).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
    expect(screen.getByRole('radio', { name: SECONDS })).toBeChecked()
  })

  it('is the earlier of the two where the run reads both, and the archive held the chain first', async () => {
    const days = [day('2026-10-26', 'spot', 'chain'), day(LAST, 'spot', 'chain')]
    renderAt(SETUP, worldOf({ underlying: STOCK, days, over: [['2026-10-19', LAST]] }))
    await userEvent.click(await screen.findByRole('checkbox', { name: OTHER_DAYS }))
    expect(
      await screen.findByText("Starts 2026-10-19, the first day of RELIANCE's option chain in seconds data or minute candles."),
    ).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', LAST])
  })

  it('runs over exactly the dates typed, before that day too', async () => {
    const { sent } = await onMinutes(
      { underlying: INDEX, days: BANKNIFTY_DAYS, over: [['2018-10-10', LAST], ['2018-01-01', LAST], ['2018-01-01', '2019-12-31']] },
      { routes: { 'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202) } },
    )
    await screen.findByText(/^Starts 2018-10-10/)
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2018-01-01' } })
    fireEvent.change(screen.getByLabelText('To'), { target: { value: '2019-12-31' } })
    expect(screen.getByText(OWN)).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '1m')
    await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'adverse')
    await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '0')
    await userEvent.selectOptions(screen.getByLabelText('IV form'), 'fyers')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ date_from: '2018-01-01', date_to: '2019-12-31' })
  })

  it('is not made up for a stock whose candles hold no chain: the archive\'s days stay, and the words say so', async () => {
    const days = [day('2019-01-01', 'spot'), day(LAST, 'spot')]
    await onMinutes({ underlying: STOCK, legs: [EQUITY_LEG], days, instruments: [{ instrument: 'equity' }] })
    expect(
      await screen.findByText(
        'Starts 2026-10-19, the first day of seconds data: minute candles hold no option chain of RELIANCE to start from, so choose a year or All for more.',
      ),
    ).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
    await userEvent.click(within(screen.getByRole('group', { name: 'Years' })).getByRole('button', { name: 'All' }))
    expect(dates()).toEqual(['2019-01-01', LAST])
  })

  it("bounds the years a hold-out's form offers, which chooses no date", async () => {
    const world = worldOf({ underlying: INDEX, legs: [FUTURE_LEG], days: BANKNIFTY_DAYS, instruments: [{ instrument: 'futures' }] })
    renderAt('/strategies/s1', {
      ...world,
      'GET /api/v1/auth/me': signedIn('user'),
      'GET /api/v1/strategies/s1': json({ ...STRATEGY, versions: [{ version: 1, created_ts: 0 }] }),
      'GET /api/v1/strategies/s1/holdout': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
    await screen.findByRole('button', { name: '2018' })
    expect(years()).toEqual(['2018', '2020', '2026'])
    expect(['Hold-out from', 'Hold-out to'].map((label) => (screen.getByLabelText(label) as HTMLInputElement).value)).toEqual(['', ''])
  })
})

describe('the first day a run can start from', () => {
  const HELD_FROM = 'Its option chain is held from 2018-10-10; a test from an earlier day uses the nearest ones entered and names them, or is refused and says why.'
  const year = (name: string) => within(screen.getByRole('group', { name: 'Years' })).getByRole('button', { name })

  it.each([SETUP, '/sweeps/new?strategy=s1&version=1'])('is where another index starts on minutes, with the years as they were, at %s', async (path) => {
    const over: [string, string][] = [['2020-01-02', LAST], ['2018-10-10', LAST]]
    await onMinutes({ underlying: INDEX, days: BANKNIFTY_DAYS, runsFrom: { options: '2020-01-02' }, over }, { path })
    expect(await screen.findByText(`Starts 2020-01-02, the first day with a lot size and charges for BANKNIFTY. ${HELD_FROM}`)).toBeInTheDocument()
    expect(dates()).toEqual(['2020-01-02', LAST])
    expect(years()).toEqual(['All', '2018', '2020', '2026'])
    expect(year('All')).toHaveAttribute('aria-pressed', 'false')
    await userEvent.click(year('All'))
    expect(dates()).toEqual(['2018-10-10', LAST])
    expect(screen.getByText(OWN)).toBeInTheDocument()
  })

  it('is the chain\'s first day, said as before, where its rows go back that far', async () => {
    await onMinutes({ underlying: INDEX, days: BANKNIFTY_DAYS, runsFrom: { options: '2018-10-10' }, over: [['2018-10-10', LAST]] })
    expect(await screen.findByText("Starts 2018-10-10, the first day of BANKNIFTY's option chain in minute candles.")).toBeInTheDocument()
    expect(dates()).toEqual(['2018-10-10', LAST])
  })

  it('leaves NIFTY on its own date', async () => {
    const days = [day('2018-10-10', 'chain'), day('2019-02-15', 'chain'), day(LAST, 'chain')]
    await onMinutes({ underlying: { type: 'index', name: 'NIFTY' }, days, runsFrom: { options: LAST }, over: [['2019-02-15', LAST]] })
    expect(await screen.findByText("Starts 2019-02-15, where NIFTY's weekly expiries begin.")).toBeInTheDocument()
    expect(dates()).toEqual(['2019-02-15', LAST])
  })

  const STOCK_DAYS = ['2018-10-10', '2024-10-01', '2026-08-26', LAST].map((date) => day(date, 'chain', 'futures', 'spot'))
  const STOCK_FROM = { options: '2026-08-26', futures: '2026-08-26', equity: '2024-10-01' }

  it.each([
    ['options', OPTION_LEG, '2026-08-26', 'a lot size and charges'],
    ['futures', FUTURE_LEG, '2026-08-26', 'a lot size and charges'],
    ['equity', EQUITY_LEG, '2024-10-01', 'charges'],
  ] as const)('is judged by the rows of the %s a stock strategy trades alone', async (instrument, leg, from, needs) => {
    const world = { underlying: STOCK, legs: [leg], days: STOCK_DAYS, runsFrom: STOCK_FROM, instruments: [{ instrument }] }
    await onMinutes({ ...world, over: [[from, LAST]] })
    expect(await screen.findByText(`Starts ${from}, the first day with ${needs} for RELIANCE. ${HELD_FROM}`)).toBeInTheDocument()
    expect(dates()).toEqual([from, LAST])
  })

  it("is not made up where no day has the rows: the archive's days stay, and the words say why", async () => {
    await onMinutes({ underlying: INDEX, days: BANKNIFTY_DAYS, runsFrom: { options: null } })
    expect(
      await screen.findByText(
        "Starts 2026-10-19, the first day of seconds data: no day of BANKNIFTY's option chain in minute candles has a lot size and charges of its own. A test there uses the nearest ones entered and names them, or is refused and says why.",
      ),
    ).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', '2026-10-28'])
    expect(years()).toEqual(['All', '2018', '2020', '2026'])
  })

  it("counts the archive's first day, which the archive backs wherever the run may read both", async () => {
    const days = [day('2018-10-10', 'chain'), day(LAST, 'chain')]
    renderAt(SETUP, worldOf({ underlying: INDEX, days, runsFrom: { options: LAST }, over: [['2026-10-19', LAST]] }))
    await userEvent.click(await screen.findByRole('checkbox', { name: OTHER_DAYS }))
    expect(await screen.findByText(`Starts 2026-10-19, the first day with a lot size and charges for BANKNIFTY. ${HELD_FROM}`)).toBeInTheDocument()
    expect(dates()).toEqual(['2026-10-19', LAST])
  })

  it("leaves the years a hold-out's form offers as they were", async () => {
    renderAt('/strategies/s1', {
      ...worldOf({ underlying: INDEX, days: BANKNIFTY_DAYS, runsFrom: { options: '2020-01-02' } }),
      'GET /api/v1/auth/me': signedIn('user'),
      'GET /api/v1/strategies/s1': json({ ...STRATEGY, versions: [{ version: 1, created_ts: 0 }] }),
      'GET /api/v1/strategies/s1/holdout': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
    await screen.findByRole('button', { name: '2018' })
    expect(years()).toEqual(['2018', '2020', '2026'])
  })
})
