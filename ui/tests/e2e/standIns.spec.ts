import { type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { FIXTURE_HOOK_MS, FIXTURE_ORIGIN, type FixtureApp, read, signedIn, startFixtureApp, stopFixtureApp } from './fixtureApp'
import { csrfOf, rowOfStarted, savedStraddle, startedJob } from './support'

test.describe.configure({ mode: 'serial' })
test.use({ baseURL: FIXTURE_ORIGIN })

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const CANDLES = `${repository}tests/fixtures/candles/RUN`
const SHOTS = `${repository}.temp/e2e/stand-ins/shots`
const NOTE = 'Lot sizes and charges that stand in'
const DATES = { from: '2026-07-28', to: '2026-07-30' }
const LOT = 'Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-08-05, used for contracts expiring 2026-07-28 to 2026-08-04'
const LOTS = '/api/v1/admin/lot-sizes'

interface LotRow {
  id: number
  underlying: string
  instrument_kind: string
  lot_size: number
}

const held: { app?: FixtureApp } = {}

test.beforeAll(async () => {
  test.setTimeout(FIXTURE_HOOK_MS)
  held.app = await startFixtureApp({ env: { SSP_CANDLES_DIR: CANDLES } })
})

test.afterAll(async () => {
  await stopFixtureApp(held.app)
})

async function firstLotFrom(page: Page, firstExpiry: string) {
  const { items } = await read<{ items: LotRow[] }>(page.request, LOTS)
  const own = items.filter((row) => row.underlying === 'NIFTY' && row.instrument_kind === 'index_option')
  const headers = { 'X-SSP-CSRF': await csrfOf(page) }
  for (const row of own) {
    const first = row.lot_size === 65 ? firstExpiry : '2027-01-05'
    const data = { underlying: row.underlying, instrument_kind: row.instrument_kind, lot_size: row.lot_size, first_expiry: first }
    const changed = await page.request.patch(`${LOTS}/${row.id}`, { headers, data })
    expect(changed.ok(), await changed.text()).toBe(true)
  }
}

async function shot(page: Page, name: string) {
  for (const theme of ['dark', 'light'] as const) {
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
    await page.evaluate(() => document.fonts.ready)
    mkdirSync(SHOTS, { recursive: true })
    await page.getByRole('note', { name: NOTE }).scrollIntoViewIfNeeded()
    await page.screenshot({ path: `${SHOTS}/${name}-${theme}.png` })
  }
}

test('a test over dates with no lot size of their own names the one it uses before Start, runs, and names it above its result', async ({ page }) => {
  test.setTimeout(120_000)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await signedIn(page)
  await firstLotFrom(page, '2026-08-05')
  await savedStraddle(page, 'the straddle on a stand-in')
  await page.getByRole('radio', { name: 'Minutes: FYERS candles' }).check()
  await page.getByLabel('From', { exact: true }).fill(DATES.from)
  await page.getByLabel('To', { exact: true }).fill(DATES.to)
  const before = page.getByRole('note', { name: NOTE })
  await expect(before).toContainText('so the nearest ones entered will be used.')
  await expect(before.getByRole('listitem')).toHaveText([LOT])
  await shot(page, 'setup')
  await page.getByLabel('Bar timeframe').selectOption('1m')
  await page.getByLabel('Candle path').selectOption('adverse')
  await page.getByLabel('Candle slippage, paise').fill('0')
  await page.getByLabel('IV form').selectOption('black76')
  const started = startedJob(page, 'runs')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const newest = await rowOfStarted(page, started)
  await expect(newest).toContainText('done', { timeout: 60_000 })
  await newest.getByRole('link').first().click()
  const after = page.getByRole('note', { name: NOTE })
  await expect(after).toContainText('so the nearest ones entered were used.')
  await expect(after.getByRole('listitem')).toHaveText([LOT])
  await shot(page, 'result')
})
