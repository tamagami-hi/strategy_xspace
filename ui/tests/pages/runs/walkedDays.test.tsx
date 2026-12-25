import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { Catalogue } from '../../../src/api/types'
import type { CandleDays } from '../../../src/api/types/market'
import type { SetupSpec } from '../../../src/api/types/runs'
import { runnableDates, walkedDays } from '../../../src/pages/runs/walkedDays'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt } from '../../support/routed'
import { json } from '../admin/serve'
import { EQUITY_LEG, FUTURE_LEG, OPTION_LEG, RANGE, SETUP, strategyRoutes } from './setupFixtures'

const OCTOBER = { from: '2026-10-19', to: '2026-10-28' }

function read(days: CandleDays['days'], coarse?: string[]): CandleDays {
  return {
    source: 'index:NIFTY',
    timeframe: '1MIN',
    step_seconds: 60,
    days,
    skipped: { partial: 0, misnamed: 0, wrong_year: 0 },
    unreadable: [],
    reason: null,
    ...(coarse && { coarse_days: coarse }),
  }
}

function trading(...legs: object[]) {
  return { underlying: { type: 'stock', symbol: 'RELIANCE' }, legs } as unknown as SetupSpec
}

const CHAIN_AND_SPOT = [
  { date: '2026-10-16', spot: true, chain: true },
  { date: '2026-10-19', spot: true, chain: true },
  { date: '2026-10-20', spot: true, chain: false },
  { date: '2026-10-21', spot: false, chain: true },
]

describe('the candle days a run would walk', () => {
  it("leaves out an index's days that hold its spot alone", () => {
    expect(walkedDays(read(CHAIN_AND_SPOT), trading(OPTION_LEG), OCTOBER)).toBe(2)
  })

  it('adds the days only the chosen timeframe’s own folder holds, inside the range', () => {
    const five = read(CHAIN_AND_SPOT, ['2026-10-15', '2026-10-22'])
    expect(walkedDays(five, trading(OPTION_LEG), OCTOBER)).toBe(3)
  })

  it("counts a stock's day only where every leg's file is held", () => {
    const days = read([
      { date: '2026-10-19', spot: true, futures: true, chain: false },
      { date: '2026-10-20', spot: false, futures: true, chain: false },
      { date: '2026-10-21', spot: true, futures: false, chain: true },
    ])
    expect(walkedDays(days, trading(FUTURE_LEG), OCTOBER)).toBe(2)
    expect(walkedDays(days, trading(EQUITY_LEG), OCTOBER)).toBe(2)
    expect(walkedDays(days, trading(FUTURE_LEG, EQUITY_LEG), OCTOBER)).toBe(1)
  })
})

describe('the chain days a run can start from', () => {
  const from = (runs: CandleDays['runs_from'], days = CHAIN_AND_SPOT, coarse?: string[]) => ({ ...read(days, coarse), runs_from: runs })
  const CHAIN = ['2026-10-16', '2026-10-19', '2026-10-21']

  it('are every chain day where the server names no first day', () => {
    expect(runnableDates(read(CHAIN_AND_SPOT), trading(OPTION_LEG))).toEqual(CHAIN)
    expect(runnableDates(from({ equity: '2026-10-21' }), trading(OPTION_LEG))).toEqual(CHAIN)
  })

  it("begin at the server's first day for the options, a coarser day of the chain included", () => {
    expect(runnableDates(from({ options: '2026-10-19' }), trading(OPTION_LEG))).toEqual(CHAIN.slice(1))
    const five = from({ options: '2026-10-18' }, CHAIN_AND_SPOT, ['2026-10-15', '2026-10-18'])
    expect(runnableDates(five, trading(OPTION_LEG))).toEqual(['2026-10-19', '2026-10-21', '2026-10-18'])
  })

  it('are none where no day has the rows of an instrument the strategy trades', () => {
    expect(runnableDates(from({ options: null }), trading(OPTION_LEG))).toEqual([])
    expect(runnableDates(from({ options: null, equity: '2026-10-19' }), trading(EQUITY_LEG))).toEqual(['2026-10-19'])
    expect(runnableDates(from({ options: null, equity: '2026-10-19' }), trading(OPTION_LEG, EQUITY_LEG))).toEqual([])
  })

  it('are from the latest first day of the instruments traded, and none after the last day walked', () => {
    const days = CHAIN_AND_SPOT.map((day) => ({ ...day, futures: day.date < '2026-10-21' }))
    const runs = { options: '2026-10-16', futures: '2026-10-19', equity: '2026-10-21' }
    expect(runnableDates(from(runs, days), trading(OPTION_LEG, FUTURE_LEG))).toEqual(['2026-10-19'])
    expect(runnableDates(from({ ...runs, futures: '2026-10-21' }, days), trading(FUTURE_LEG))).toEqual([])
  })
})

const MINUTES_HELD: Catalogue = {
  ...CATALOGUE,
  underlyings: CATALOGUE.underlyings.map((entry) =>
    entry.name === 'NIFTY' ? { ...entry, sources: ['seconds', 'minutes'], minute_instruments: ['options'] } : entry,
  ),
}

describe('run setup', () => {
  it('asks for the chosen timeframe and counts the days its run walks', async () => {
    const asked = 'GET /api/v1/market/candle-days?source=index:NIFTY'
    renderAt(SETUP, {
      ...strategyRoutes(),
      [`GET /api/v1/market/underlyings${RANGE}`]: json(MINUTES_HELD),
      [asked]: json(read(CHAIN_AND_SPOT)),
      [`${asked}&timeframe=5m`]: json(read(CHAIN_AND_SPOT, ['2026-10-22'])),
    })
    await userEvent.click(await screen.findByRole('radio', { name: 'Minutes: FYERS candles' }))
    const minutes = screen.getByRole('group', { name: 'On minute candles' })
    expect(await within(minutes).findByText('NIFTY: 2 days of minute candles in this range')).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '5m')
    expect(await within(minutes).findByText('NIFTY: 3 days of minute candles in this range')).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '1m')
    expect(await within(minutes).findByText('NIFTY: 2 days of minute candles in this range')).toBeInTheDocument()
  })
})
