import { type Page, expect, test } from '@playwright/test'
import { randomBytes } from 'node:crypto'
import { copyFileSync, cpSync, mkdirSync, rmSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { FIXTURE_HOOK_MS, FIXTURE_ORIGIN, type FixtureApp, signedIn, startFixtureApp, stopFixtureApp } from './fixtureApp'
import { rowOfStarted, savedStraddle, startedJob } from './support'

test.describe.configure({ mode: 'serial' })
test.use({ baseURL: FIXTURE_ORIGIN })

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const HELD = `${repository}tests/fixtures/candles/RUN`
const CANDLES = `${repository}.temp/e2e/years/candles/${randomBytes(8).toString('hex')}`
const SHOTS = `${repository}.temp/e2e/years/shots`
const MADE_DAYS = ['2018-10-10', '2019-02-15', '2020-01-02', '2021-01-04', '2022-01-03', '2023-01-02', '2024-01-02', '2025-01-02']
const LAST = '2026-07-31'
const YEARS = ['2019', '2020', '2021', '2022', '2023', '2024', '2025', '2026']
const WEEKLY = "Starts 2019-02-15, where NIFTY's weekly expiries begin."
const OTHER = { name: 'BANKNIFTY', spotAlone: '2017-10-03', days: ['2018-10-10', '2020-01-02', '2023-01-02', '2025-01-02', LAST], runsFrom: '2025-01-02' }
const ROWS = 'Starts 2025-01-02, the first day with a lot size and charges for BANKNIFTY. Its option chain is held from 2018-10-10; a test from an earlier day uses the nearest ones entered and names them, or is refused and says why.'
const OWN = { from: '2026-07-28', to: '2026-07-30' }

const held: { app?: FixtureApp } = {}

test.beforeAll(async () => {
  test.setTimeout(FIXTURE_HOOK_MS)
  cpSync(HELD, CANDLES, { recursive: true })
  for (const kind of ['CHAIN', 'INDEX'] as const) {
    makeDays(kind, 'NIFTY', MADE_DAYS)
    makeDays(kind, OTHER.name, OTHER.days)
  }
  makeDays('INDEX', OTHER.name, [OTHER.spotAlone])
  held.app = await startFixtureApp({ env: { SSP_CANDLES_DIR: CANDLES } })
})

test.afterAll(async () => {
  await stopFixtureApp(held.app)
  rmSync(CANDLES, { recursive: true, force: true })
})

function makeDays(kind: 'CHAIN' | 'INDEX', name: string, days: string[]) {
  const folder = `${CANDLES}/1MIN/${kind}/NSE`
  for (const day of days) {
    const year = `${folder}/${name}/${day.slice(0, 4)}`
    mkdirSync(year, { recursive: true })
    copyFileSync(`${folder}/NIFTY/2026/${LAST}.bin.zst`, `${year}/${day}.bin.zst`)
  }
}

async function datesAre(page: Page, from: string, to: string) {
  await expect(page.getByLabel('From', { exact: true })).toHaveValue(from)
  await expect(page.getByLabel('To', { exact: true })).toHaveValue(to)
}

async function candleFields(page: Page) {
  await page.getByLabel('Bar timeframe').selectOption('1m')
  await page.getByLabel('Candle path').selectOption('adverse')
  await page.getByLabel('Candle slippage, paise').fill('0')
  await page.getByLabel('IV form').selectOption('black76')
}

async function shot(page: Page, name: string, theme: 'dark' | 'light') {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
  await page.evaluate(() => document.fonts.ready)
  mkdirSync(SHOTS, { recursive: true })
  await page.screenshot({ path: `${SHOTS}/${name}-${theme}.png` })
}

test('a test starts at the weekly expiries, takes a year by a click, and runs over exactly the dates typed', async ({ page }) => {
  test.setTimeout(120_000)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await signedIn(page)
  await savedStraddle(page, 'the straddle by years')
  await expect(page.getByText(/^Starts 2026-\d\d-\d\d, the first day of seconds data\.$/)).toBeVisible()
  await page.getByRole('radio', { name: 'Minutes: FYERS candles' }).check()
  await expect(page.getByText(WEEKLY)).toBeVisible()
  await datesAre(page, '2019-02-15', LAST)
  const years = page.getByRole('group', { name: 'Years' })
  await expect(years.getByRole('button')).toHaveText([/All$/, ...YEARS.map((year) => new RegExp(`${year}$`))])
  const tops = await years.getByRole('button').evaluateAll((buttons) => buttons.map((button) => button.getBoundingClientRect().top))
  expect(new Set(tops).size, 'the years sit on one row').toBe(1)
  await expect(page.getByRole('radio', { name: 'Seconds: the archive, per second' })).toBeEnabled()

  await years.getByRole('button', { name: '2024' }).click()
  await datesAre(page, '2024-01-01', '2024-12-31')
  await years.getByRole('button', { name: '2022' }).focus()
  await page.keyboard.press('Enter')
  await datesAre(page, '2022-01-01', '2024-12-31')
  await page.getByLabel('To', { exact: true }).fill('2025-06-30')
  await expect(years.getByRole('button', { name: '2025' })).toHaveAttribute('aria-pressed', 'mixed')
  await page.getByLabel('To', { exact: true }).blur()
  for (const theme of ['dark', 'light'] as const) {
    await shot(page, 'years', theme)
  }

  await page.getByLabel('From', { exact: true }).fill(OWN.from)
  await page.getByLabel('To', { exact: true }).fill(OWN.to)
  await expect(page.getByText('Your own dates: the test uses exactly these.')).toBeVisible()
  await candleFields(page)
  await datesAre(page, OWN.from, OWN.to)
  const started = startedJob(page, 'runs')
  await page.getByRole('button', { name: 'Start' }).click()
  const body = (await started).request().postDataJSON()
  expect([body.date_from, body.date_to, body.data_mode]).toEqual([OWN.from, OWN.to, 'ohlc'])
  await expect(page).toHaveURL(/\/jobs$/)
  const newest = await rowOfStarted(page, started)
  await expect(newest).toContainText('done', { timeout: 60_000 })
  await newest.getByRole('link').first().click()
  await expect(page.getByText(`${OWN.from} to ${OWN.to}`).first()).toBeVisible()
})

test('another index starts on the first day a run is accepted from and says so, and an earlier date typed is refused by the server', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await signedIn(page)
  await savedStraddle(page, 'the straddle of another index', OTHER.name)
  await page.getByRole('radio', { name: 'Minutes: FYERS candles' }).check()
  await expect(page.getByText(ROWS)).toBeVisible()
  await datesAre(page, OTHER.runsFrom, LAST)
  await expect(page.getByRole('group', { name: 'Years' }).getByRole('button')).toHaveText([/All$/, /2018$/, /2020$/, /2023$/, /2025$/, /2026$/])
  for (const theme of ['dark', 'light'] as const) {
    await shot(page, 'rows-start', theme)
  }
  await page.getByLabel('From', { exact: true }).fill(OTHER.spotAlone)
  await datesAre(page, OTHER.spotAlone, LAST)
  await expect(page.getByText('Your own dates: the test uses exactly these.')).toBeVisible()
  await candleFields(page)
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page.getByText('the catalogue cannot back BANKNIFTY over the range asked')).toBeVisible()
  await page.getByLabel('From', { exact: true }).fill(OTHER.runsFrom)
  const started = startedJob(page, 'runs')
  await page.getByRole('button', { name: 'Start' }).click()
  expect((await started).request().postDataJSON().date_from).toBe(OTHER.runsFrom)
  await expect(page).toHaveURL(/\/jobs$/)
})
