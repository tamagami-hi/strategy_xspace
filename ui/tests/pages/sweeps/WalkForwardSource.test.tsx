import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt } from '../../support/routed'
import { changes, json } from '../admin/serve'
import { RANGE, strategyRoutes } from '../runs/setupFixtures'
import { PARAMETERS } from './fixtures'

const BOTH_HELD = {
  ...CATALOGUE,
  underlyings: CATALOGUE.underlyings.map((entry) =>
    entry.name === 'NIFTY' ? { ...entry, sources: ['seconds', 'minutes'], minute_instruments: ['options'] } : entry,
  ),
}
const SECONDS = 'Seconds: the archive, per second'
const MINUTES = 'Minutes: FYERS candles'
const BOXES = {
  [SECONDS]: 'Run the days only the candles hold too, on minute candles',
  [MINUTES]: 'Run the days only the archive holds too, per second',
}

async function walkForward(choice: typeof SECONDS | typeof MINUTES, ticked: boolean) {
  const { sent } = renderAt('/sweeps/new?strategy=s1&version=1', {
    ...strategyRoutes({ parameters: PARAMETERS }),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(BOTH_HELD),
    'GET /api/v1/sweeps?strategy_id=s1&limit=1': json({ items: [], next_cursor: null, total: 0 }),
    'POST /api/v1/sweeps/walk-forward': json({ sweep_id: 'w1', trials_total: 18, job_id: 'j1', starts_after_ts: null }, 202),
  })
  await screen.findByRole('table', { name: 'The parameters' })
  await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
  await userEvent.click(await screen.findByRole('radio', { name: choice }))
  const box = screen.getByRole('checkbox', { name: BOXES[choice] })
  expect(box).not.toBeChecked()
  if (ticked) {
    await userEvent.click(box)
  }
  if (ticked || choice === MINUTES) {
    await userEvent.selectOptions(screen.getByLabelText('Bar timeframe'), '15m')
    await userEvent.selectOptions(screen.getByLabelText('Candle path'), 'high_first')
    await userEvent.type(screen.getByLabelText('Candle slippage, paise'), '0')
    await userEvent.selectOptions(screen.getByLabelText('IV form'), 'black76_frames')
  }
  await userEvent.click(screen.getByRole('checkbox', { name: 'Walk-forward' }))
  await userEvent.type(screen.getByLabelText('In-sample days'), '4')
  await userEvent.type(screen.getByLabelText('Out-of-sample days'), '2')
  await userEvent.type(screen.getByLabelText('Step days'), '1')
  await userEvent.click(screen.getByRole('radio', { name: 'rolling' }))
  await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
  await userEvent.click(screen.getByRole('button', { name: 'Start' }))
  await waitFor(() => expect(changes(sent)).toHaveLength(1))
  expect(changes(sent)[0].path).toBe('/api/v1/sweeps/walk-forward')
  return changes(sent)[0].body as { data_mode: string; candles?: { prefer?: string } }
}

describe("a walk-forward's data (PRJ-25)", () => {
  it.each([
    [SECONDS, 'per_second'],
    [MINUTES, 'ohlc'],
  ] as const)('reads %s alone where the range holds both and the box is left unticked', async (choice, mode) => {
    const body = await walkForward(choice, false)
    expect(body.data_mode).toBe(mode)
    expect(body.candles?.prefer).toBeUndefined()
  })

  it.each([
    [SECONDS, 'seconds'],
    [MINUTES, 'minutes'],
  ] as const)('reads both, %s first, only once its box is ticked', async (choice, prefer) => {
    const body = await walkForward(choice, true)
    expect([body.data_mode, body.candles?.prefer]).toEqual(['hybrid', prefer])
  })
})
