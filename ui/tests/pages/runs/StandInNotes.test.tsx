import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { standInsMode } from '../../../src/pages/runs/StandInNotes'
import { DAY, PATH, PICKING, pickTheStraddle, replayRoutes } from '../../replay/page'
import { renderAt, signedIn } from '../../support/routed'
import { CHARGES, LOT, asked } from '../../support/standIns'
import { json } from '../admin/serve'
import { PARAMETERS } from '../sweeps/fixtures'
import { RANGE, SETUP, strategyRoutes } from './setupFixtures'
import { CATALOGUE } from '../../builder/catalogue'

vi.mock('lightweight-charts', async () => (await import('../../replay/lightweightCharts')).fakeCharts())

const NAME = 'Lot sizes and charges that stand in'
const FOUND = json({ notes: [LOT, CHARGES] })
const MARKET = { [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE) }
const SETTLED_MS = 400
const OLDER = { own_rows_from: '2026-10-20' }
const IN_RANGE = asked(1, 'from=2026-10-19&to=2026-10-28', 'per_second')

async function named(within_: { findByRole: typeof screen.findByRole } = screen) {
  const note = await within_.findByRole('note', { name: NAME })
  return within(note).getAllByRole('listitem').map((item) => item.textContent)
}

describe('what would stand in is named before the run', () => {
  it('in run setup, for the range and the data chosen', async () => {
    renderAt(SETUP, { ...strategyRoutes({}, OLDER), ...MARKET, [IN_RANGE]: FOUND })
    expect(await named()).toEqual([LOT, CHARGES])
  })

  it('and says so when it cannot be read', async () => {
    const failed = json({ error: { code: 'internal', message: 'the catalogue is gone' } }, 500)
    renderAt(SETUP, { ...strategyRoutes({}, OLDER), ...MARKET, [IN_RANGE]: failed })
    const said = 'The lot sizes and charges that would stand in could not be read: the catalogue is gone'
    expect(await screen.findByText(said)).toBeInTheDocument()
  })

  it.each([['2026-10-19'], [null]])('and asks nothing where the first day with rows of its own is %s', async (own) => {
    const { sent } = renderAt(SETUP, { ...strategyRoutes({}, { own_rows_from: own }), ...MARKET, [IN_RANGE]: FOUND })
    await expect(screen.findByRole('note', { name: NAME }, { timeout: SETTLED_MS })).rejects.toThrow()
    expect(sent.map((one) => one.path)).toContain(`/api/v1/market/underlyings${RANGE}`)
    expect(sent.filter((one) => one.path.includes('/stand-ins?'))).toEqual([])
  })

  it('in sweep setup', async () => {
    renderAt('/sweeps/new?strategy=s1&version=1', {
      ...strategyRoutes({ parameters: PARAMETERS }, OLDER),
      ...MARKET,
      [IN_RANGE]: FOUND,
      'GET /api/v1/sweeps?strategy_id=s1&limit=1': json({ items: [], next_cursor: null, total: 0 }),
    })
    expect(await named()).toEqual([LOT, CHARGES])
  })

  it('in the hold-out form, for the hold-out dates', async () => {
    const strategy = 'GET /api/v1/strategies/s1'
    const versions = [{ version: 1, created_ts: 0 }]
    renderAt('/strategies/s1', {
      'GET /api/v1/auth/me': signedIn('user'),
      ...strategyRoutes({}, { own_rows_from: '2026-10-28' }),
      'GET /api/v1/market/underlyings?from=2026-10-27&to=2026-10-28': json(CATALOGUE),
      [asked(1, 'from=2026-10-27&to=2026-10-28', 'per_second')]: FOUND,
      [strategy]: json({ id: 's1', name: 'straddle', description: null, latest_version: 1, archived: false, versions, copied_from: null }),
      [`${strategy}/holdout`]: json({
        holdout_id: 'h1',
        from_date: '2026-10-27',
        to_date: '2026-10-28',
        locked_ts: 0,
        spent_ts: null,
        spent_run_id: null,
      }),
    })
    await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
    expect(await named(within(await screen.findByRole('group', { name: 'Hold-out' })))).toEqual([LOT, CHARGES])
  })

  it('beside the strategy picked for a replay, for its day', async () => {
    const version = { 'GET /api/v1/strategies/s1/versions/3': json({ version: 3, spec: {}, own_rows_from: '2099-01-01' }) }
    renderAt(PATH, replayRoutes({ ...PICKING, ...version, [asked(3, `from=${DAY}&to=${DAY}`, 'per_second')]: FOUND }))
    await pickTheStraddle()
    expect(await named()).toEqual([LOT, CHARGES])
  })
})

describe('the data asked about', () => {
  it('is both sources where either fills the other or both run side by side', () => {
    expect(standInsMode('seconds', false)).toBe('per_second')
    expect(standInsMode('minutes', false)).toBe('ohlc')
    expect(standInsMode('minutes', true)).toBe('hybrid')
    expect(standInsMode('both', false)).toBe('hybrid')
    expect(standInsMode(null, false)).toBeNull()
  })
})
