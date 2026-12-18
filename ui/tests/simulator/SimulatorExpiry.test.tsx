import { screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { DAY } from '../replay/page'
import { renderAt } from '../support/routed'
import { SIM_PATH, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const EXPIRY_DAY = '2026-10-27'
const UNKNOWN = '2026-10-28'

function marketDay(date: string, expiry: string | null) {
  return { date, in_store: true, seconds: 22_460, expiry, schema_version: 2, axis_trusted: true }
}

const DAYS = { days: [marketDay(EXPIRY_DAY, EXPIRY_DAY), marketDay(UNKNOWN, null), marketDay(DAY, '2026-11-03')] }

function marked(option: HTMLElement) {
  return [option.textContent, option.getAttribute('title')]
}

describe('expiry days in the simulator', () => {
  it('marks the expiry day in the day it opens and in the time bar, and no other day', async () => {
    await simulate(simRoutes({ 'GET /api/v1/market/days?source=index:NIFTY': json(DAYS) }), simState(0))
    const dates = within(within(screen.getByRole('group', { name: 'Time' })).getByLabelText('Date')).getAllByRole('option')
    expect(dates.map(marked)).toEqual([
      [DAY, null],
      [UNKNOWN, null],
      [`${EXPIRY_DAY} ◆ expiry day`, 'Expiry day'],
    ])
  })

  it('marks the expiry day among the days to open', async () => {
    renderAt(SIM_PATH, simRoutes({ 'GET /api/v1/market/days?source=index:NIFTY': json(DAYS) }))
    await screen.findByRole('option', { name: /^2026-10-27/ })
    const day = within(screen.getByRole('form', { name: 'Open a day' }))
    expect(marked(day.getByRole('option', { name: /^2026-10-27/ }))).toEqual([`${EXPIRY_DAY} ◆ expiry day`, 'Expiry day'])
    expect(marked(day.getByRole('option', { name: /^2026-10-28/ }))).toEqual([UNKNOWN, null])
  })
})
