import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { DAY } from '../replay/page'
import { renderAt } from '../support/routed'
import { SIM_PATH, pressOpen, simRoutes } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const HELD = {
  source: 'index:NIFTY',
  reason: null,
  unreadable: [],
  days: [{ date: DAY, spot: true, chain: true, vix: true, expiry: '2026-11-03' }],
}

async function openedOn(data: 'seconds' | 'candles') {
  const { sent } = renderAt(SIM_PATH, simRoutes({ 'GET /api/v1/market/candle-days?source=index:NIFTY': json(HELD) }))
  const picker = await screen.findByLabelText('Data')
  expect(picker).toHaveValue('seconds')
  await userEvent.selectOptions(picker, data)
  await pressOpen()
  await waitFor(() => expect(changes(sent).some((each) => each.path === '/api/v1/replays')).toBe(true))
  return changes(sent).find((each) => each.path === '/api/v1/replays')?.body
}

describe("the simulator's data on a day both sources hold (PRJ-25)", () => {
  it('opens the seconds, naming no other source', async () => {
    expect(await openedOn('seconds')).toEqual({ date: DAY, underlying: 'NIFTY' })
  })

  it('opens the candles only once they are chosen', async () => {
    expect(await openedOn('candles')).toEqual({ date: DAY, underlying: 'NIFTY', source: 'candles' })
  })
})
