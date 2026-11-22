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
