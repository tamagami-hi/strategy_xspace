import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Catalogue } from '../../src/api/types'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { resetCharts } from './lightweightCharts'
import { CATALOGUE, DAY, replayRoutes } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const EXPIRY_DAY = '2026-11-03'
const ORDINARY = '2026-10-29'
const UNKNOWN = '2026-10-30'
const MINUTE_EXPIRY = '2019-03-28'
const MINUTE_ORDINARY = '2019-03-27'
const NO_SKIPS = { partial: 0, misnamed: 0, wrong_year: 0 }

function marketDay(date: string, expiry: string | null) {
  return { date, in_store: true, seconds: 22_460, expiry, schema_version: 2, axis_trusted: true }
}

function candleDays(source: string, days: object[]) {
  return { source, timeframe: '1MIN', step_seconds: 60, days, skipped: NO_SKIPS, unreadable: [], reason: null }
}

const WITH_SENSEX: Catalogue = {
  ...CATALOGUE,
  underlyings: [...CATALOGUE.underlyings, { ...CATALOGUE.underlyings[0], name: 'SENSEX', exchange: 'BSE' }],
}

function routes() {
  return replayRoutes({
    'GET /api/v1/market/underlyings': json(WITH_SENSEX),
    'GET /api/v1/market/days?source=index:NIFTY': json({
      days: [marketDay(EXPIRY_DAY, EXPIRY_DAY), marketDay(ORDINARY, EXPIRY_DAY), marketDay(UNKNOWN, null)],
    }),
    'GET /api/v1/market/candle-days?source=index:NIFTY': json(
      candleDays('index:NIFTY', [
        { date: MINUTE_ORDINARY, spot: true, chain: true, vix: true, expiry: MINUTE_EXPIRY },
        { date: MINUTE_EXPIRY, spot: true, chain: true, vix: true, expiry: MINUTE_EXPIRY },
      ]),
    ),
    'GET /api/v1/market/days?source=index:SENSEX': json({ days: [marketDay(ORDINARY, ORDINARY)] }),
  })
}

function option(date: string) {
  return within(screen.getByLabelText('Day')).getByRole('option', { name: new RegExp(`^${date} `) })
}

describe('expiry days in the replay day picker', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it("marks the day whose own chain expires that day, from the archive's days and the candle days, and no other", async () => {
    renderAt(`/replay?date=${DAY}&underlying=NIFTY`, routes())
    await screen.findByRole('option', { name: new RegExp(`^${MINUTE_EXPIRY} `) })
    expect(option(EXPIRY_DAY)).toHaveTextContent(`${EXPIRY_DAY} ◆ expiry day (seconds)`)
    expect(option(EXPIRY_DAY)).toHaveAttribute('title', 'Expiry day')
    expect(option(MINUTE_EXPIRY)).toHaveTextContent(`${MINUTE_EXPIRY} ◆ expiry day (minute candles)`)
    expect(option(MINUTE_EXPIRY)).toHaveAttribute('title', 'Expiry day')
    for (const date of [ORDINARY, UNKNOWN, MINUTE_ORDINARY]) {
      expect(option(date).textContent).not.toMatch(/expiry/)
      expect(option(date)).not.toHaveAttribute('title')
    }
  })

  it("marks a SENSEX day by SENSEX's own expiry, not NIFTY's", async () => {
    renderAt(`/replay?date=${DAY}&underlying=NIFTY`, routes())
    await screen.findByRole('option', { name: new RegExp(`^${ORDINARY} `) })
    expect(option(ORDINARY)).not.toHaveAttribute('title')
    await userEvent.selectOptions(screen.getByLabelText('Underlying'), 'SENSEX')
    expect(await screen.findByRole('option', { name: `${ORDINARY} ◆ expiry day` })).toHaveAttribute('title', 'Expiry day')
  })
})
