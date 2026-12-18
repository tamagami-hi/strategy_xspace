import { type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin, patiently } from './support'

const DAYS = '/api/v1/market/candle-days?source=index:NIFTY'
const ARCHIVE_DAYS = '/api/v1/market/days?source=index:NIFTY'
const MINUTE_MS = 60_000
const IST_SHIFT_MS = 19_800_000
const DAY_MS = 86_400_000

interface CandleDay {
  date: string
  chain?: boolean
}

async function candleDays(page: Page): Promise<CandleDay[] | null> {
  const answer = await patiently(() => page.request.get(DAYS))
  if (answer.status() === 404 || answer.status() === 422) {
    return null
  }
  expect(answer.status()).toBe(200)
  return ((await answer.json()) as { days: CandleDay[] }).days
}

async function archiveDates(page: Page) {
  const answer = (await (await patiently(() => page.request.get(ARCHIVE_DAYS))).json()) as { days: { date: string }[] }
  return new Set(answer.days.map((day) => day.date))
}

async function daysToWatch(page: Page) {
  const days = await candleDays(page)
  test.skip(days === null, 'the server has no candle data: SSP_CANDLES_DIR is unset or the candle routes have not landed')
  const archived = await archiveDates(page)
  const alone = (days ?? []).filter((day) => !archived.has(day.date))
  return {
    chained: alone.find((day) => day.chain === true)?.date,
    spotOnly: alone.find((day) => day.chain === false)?.date,
  }
}

function timeOfDayIst(ms: number) {
  return (ms + IST_SHIFT_MS) % DAY_MS
}

function clockMs(text: string | null) {
  const [hours, minutes, seconds] = (text ?? '').split(':').map(Number)
  return ((hours * 60 + minutes) * 60 + seconds) * 1000
}

test('a day held only in candles opens from them: minute bars, a minute a step, and its chain from the candle file', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  const { chained: alone } = await daysToWatch(page)
  expect(alone, 'a NIFTY chain day in the candle fixtures that the archive lacks').toBeDefined()
  await page.goto(`/replay?date=${alone}&underlying=NIFTY`)
  await expect(page.getByRole('combobox', { name: 'Day' })).toHaveValue(alone ?? '')
  await expect(page.getByRole('combobox', { name: 'Strategy', exact: true })).toBeEnabled()
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toBeVisible()
  await expect(page.getByText(`Watching ${alone}, NIFTY, minute candles, without a strategy`)).toBeVisible()
  const controls = page.getByRole('region', { name: 'Controls' })
  await expect(controls).toContainText('minutes of candles')
  await expect(page.getByRole('region', { name: 'Chart 1' }).getByRole('button', { name: '1s' })).toBeDisabled()
  const before = clockMs(await clock.textContent())
  await controls.getByRole('button', { name: 'Step one minute' }).click()
  await expect.poll(async () => clockMs(await clock.textContent())).toBe(before + MINUTE_MS)
  const canvas = page.getByRole('region', { name: 'Chart 1' }).getByRole('img', { name: 'NIFTY spot', exact: true })
  await expect(canvas).not.toHaveAttribute('data-last', '')
  const lastBar = Number(await canvas.getAttribute('data-last'))
  expect(timeOfDayIst(lastBar) + MINUTE_MS, 'the last bar drawn has closed by the clock').toBeLessThanOrEqual(clockMs(await clock.textContent()))
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  const chain = page.getByRole('dialog', { name: 'The option chain at this second' })
  await expect(chain.getByRole('columnheader', { name: 'IV, FYERS or computed' }).first()).toBeVisible()
  await expect(chain.getByRole('cell', { name: 'candles hold no bid or ask' }).first()).toHaveText('—')
})

test('a day with a spot file and no chain file opens on the spot, and its chain panel says there is no chain file', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  const { spotOnly } = await daysToWatch(page)
  expect(spotOnly, 'a spot-only NIFTY day in the candle fixtures').toBeDefined()
  await page.goto(`/replay?date=${spotOnly}&underlying=NIFTY`)
  await expect(page.getByText(/^No chain file for this day: it opens with the spot/)).toBeVisible()
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await expect(page.getByText(`Watching ${spotOnly}, NIFTY, minute candles, without a strategy`)).toBeVisible()
  const picker = page.getByRole('region', { name: 'Chart 1' }).getByRole('combobox', { name: 'Chart of' })
  await expect(picker.getByRole('option', { name: 'ATM straddle' })).toBeDisabled()
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  await expect(page.getByRole('dialog', { name: 'The option chain at this second' }).getByText('No chain file for this day.')).toBeVisible()
})
