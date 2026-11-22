import { expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin } from './support'

const PHONE = { width: 375, height: 812 }
const DAY = '2026-10-28'

test('at 375 px the replay keeps to the screen, the chart first and the chain in a drawer', async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.setViewportSize(PHONE)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('button', { name: 'Step one second' }).click()
  await page.waitForLoadState('networkidle')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(PHONE.width)
  const chart = await page.getByRole('region', { name: 'Chart' }).boundingBox()
  const events = await page.getByRole('region', { name: "The strategy's events" }).boundingBox()
  expect(chart && events && chart.y < events.y).toBe(true)
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  const chain = page.getByRole('dialog', { name: 'The option chain at this second' })
  await expect(chain.getByRole('table', { name: 'Option chain' })).toBeVisible()
  await expect(chain).toBeInViewport()
  await page.keyboard.press('Escape')
  await expect(chain).toHaveCount(0)
})

test("the replay's picker delays a strategy's fills by whole seconds, 0 being the same touch", async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.getByRole('link', { name: 'New strategy' }).click()
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the delayed replay')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: 'Run the delayed replay, version 1' })).toBeVisible()
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: 'the delayed replay' })
  const delay = page.getByLabel('Fill delay, seconds')
  await expect(delay).toHaveValue('1')
  await delay.fill('0')
  await expect(page.getByRole('radio', { name: "the same second's bid or ask, optimistic" })).toBeChecked()
  await delay.fill('')
  await expect(page.getByText('The fill delay is a whole number of seconds, 0 or more')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
  await delay.fill('3')
  await expect(page.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
  const posted = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/api/v1/replays'))
  await page.getByRole('button', { name: 'Watch the day' }).click()
  expect((await posted).postDataJSON().strategy).toMatchObject({ fill_model: 'next_touch', fill_delay_seconds: 3 })
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test("a press the session's limit refused is sent again after its Retry-After, so the replay plays", async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  let refused = 0
  await page.route('**/api/v1/replays/*/control', async (route) => {
    if (refused > 0) {
      await route.continue()
      return
    }
    refused += 1
    await route.fulfill({
      status: 429,
      headers: { 'Retry-After': '1' },
      contentType: 'application/json',
      body: JSON.stringify({
        error: { code: 'rate_limited', message: 'this session has reached 20 requests a second with a burst of 40' },
      }),
    })
  })
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible()
  expect(refused).toBe(1)
  await expect(page.getByRole('alert')).toHaveCount(0)
})
