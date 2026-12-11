import { type Page, expect } from '@playwright/test'
import { DAY } from './replayFrame'
import { csrfOf, patiently } from './support'

export const SEEN_WITHIN_MS = 30_000
const OPEN = 9 * 60 * 60 + 15 * 60

export const since = (clock: string) => {
  const [hours, minutes, seconds] = clock.split(':').map(Number)
  return hours * 3600 + minutes * 60 + seconds - OPEN
}

export function leg(id: string, side: 'CE' | 'PE', risk: Record<string, unknown> = {}) {
  return {
    id,
    instrument: { type: 'option', side },
    action: 'sell',
    lots: 1,
    strike: { type: 'strike_type', selection: 'ATM' },
    risk: { stop_loss: null, target: null, trailing: null, timed_trailing: null, lock_and_trail: null, check_on: { type: 'ltp' }, ...risk },
    reentry: null,
    momentum: null,
    on_stop_loss: { open_lazy: [] },
    on_target: { open_lazy: [] },
  }
}

export function straddle(name: string, more: Record<string, unknown>) {
  return {
    schema_version: 1,
    name,
    description: 'D43: the levels drawn',
    kind: 'builder',
    underlying: { type: 'index', name: 'NIFTY' },
    session: { start: '09:15:00', end: '15:30:00' },
    strategy_type: { type: 'intraday' },
    capital: { source: 'run' },
    selection_price: 'ltp',
    on_unresolved_leg: 'skip_day',
    parameters: {},
    timing: { entry: { at: '09:20:00' }, exit_time: '15:15:00', no_reentry_after: '14:30:00' },
    filters: { dte: null, weekdays: null, vix: null, regimes: null, excluded_dates: null },
    legs: [leg('ce_short', 'CE'), leg('pe_short', 'PE')],
    lazy_legs: [],
    leg_settings: { square_off: 'partial', trail_to_breakeven: null },
    overall_risk: null,
    overall_reentry: null,
    entry: { type: 'at_time' },
    exit_conditions: [],
    slippage: { pct_of_premium: 0.5 },
    ...more,
  }
}

export const points = (value: number) => ({ type: 'points', value_paise: value })

export async function made(page: Page, spec: Record<string, unknown>) {
  const answer = await patiently(async () => page.request.post('/api/v1/strategies', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: { name: spec.name, description: 'D43', spec },
  }))
  expect(answer.status(), await answer.text()).toBe(201)
}

interface Watched {
  id: string
  first: number
}

let watching: Watched = { id: '', first: 0 }

export async function watched(page: Page, name: string) {
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${name} (NIFTY)` })
  const opened = page.waitForResponse((answer) => answer.url().endsWith('/api/v1/replays') && answer.request().method() === 'POST')
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const body = (await (await opened).json()) as { replay_id: string; grid: { first_ts: number } }
  watching = { id: body.replay_id, first: body.grid.first_ts }
  await expect(page.getByText(`Watching ${DAY}, NIFTY, with ${name}, version 1`)).toBeVisible()
  await expect(page.getByRole('form', { name: 'Open a day' })).toBeHidden()
}

export async function seekTo(page: Page, seconds: number) {
  const ts = watching.first + seconds * 1000
  const answer = await patiently(async () => page.request.post(`/api/v1/replays/${watching.id}/control`, {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: { action: 'seek', ts },
  }))
  expect(answer.status(), await answer.text()).toBe(200)
  const clock = new Date(ts).toLocaleTimeString('en-GB', { timeZone: 'Asia/Kolkata', hour12: false })
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText(clock, { timeout: SEEN_WITHIN_MS })
}

