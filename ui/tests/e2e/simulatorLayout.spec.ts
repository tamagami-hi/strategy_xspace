import { type Locator, type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const NEAR_THE_BOTTOM_REM = 2
const SIZES = [
  { width: 1280, height: 800, besideEachOther: false, moreRowsThan: 4 },
  { width: 1920, height: 1080, besideEachOther: true, moreRowsThan: 12 },
] as const

async function openTheDay(page: Page, size: { width: number; height: number }) {
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.setViewportSize(size)
  await page.goto(`/simulator?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Open the day' }).click()
  await expect(page.getByRole('table', { name: 'Option chain' }).locator('tbody tr').first()).toBeVisible()
}

async function rootFont(page: Page) {
  return page.evaluate(() => Number.parseFloat(getComputedStyle(document.documentElement).fontSize))
}

async function roomUnder(panel: Locator) {
  return panel.evaluate((box) => window.innerHeight - box.getBoundingClientRect().bottom)
}

for (const size of SIZES) {
  test(`the chain fits its panel with no sideways scroll, and the panels reach the window's bottom, at ${size.width} by ${size.height}`, async ({ page }) => {
    test.setTimeout(120_000)
    await openTheDay(page, size)
    const scroller = page.getByRole('table', { name: 'Option chain' }).locator('xpath=..')
    await expect.poll(() => scroller.evaluate((box) => box.scrollWidth - box.clientWidth)).toBe(0)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(size.width)
    const most = NEAR_THE_BOTTOM_REM * (await rootFont(page))
    const panels = size.besideEachOther ? ['Chain and positions', 'Payoff and analysis'] : ['Chain and positions']
    for (const name of panels) {
      const room = await roomUnder(page.getByRole('region', { name }))
      expect(room, `${name}: the room under it`).toBeGreaterThanOrEqual(0)
      expect(room, `${name}: the room under it`).toBeLessThanOrEqual(most)
    }
    const rows = await scroller.evaluate((box) => box.clientHeight / (box.querySelector('tbody tr')?.getBoundingClientRect().height ?? 1))
    expect(rows).toBeGreaterThan(size.moreRowsThan)
  })
}
