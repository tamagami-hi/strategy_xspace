import { type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const DESKTOP = { width: 1280, height: 800 }
const PHONE = { width: 375, height: 812 }
const RUNS = [
  { name: 'in the dark theme at 1,280 wide', viewport: DESKTOP, theme: 'dark' },
  { name: 'in the light theme at 1,280 wide', viewport: DESKTOP, theme: 'light' },
  { name: 'at 375 wide', viewport: PHONE, theme: 'dark' },
] as const

async function inTheme(page: Page, theme: string) {
  const picker = page.getByRole('banner').getByLabel('Theme')
  if (await picker.isVisible()) {
    await picker.selectOption(theme)
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
  }
}

async function sellTheAtmStraddle(page: Page) {
  const atm = page.getByRole('table', { name: 'Option chain' }).locator('tr[data-atm="true"]')
  await expect(atm).toBeVisible()
  await atm.getByRole('button', { name: /^Sell .* CE$/ }).click()
  await atm.getByRole('button', { name: /^Sell .* PE$/ }).click()
}

async function totalMtm(page: Page) {
  return (await page.getByRole('group', { name: 'Total MTM' }).innerText()).trim()
}

for (const run of RUNS) {
  test(`a day is opened, a straddle sold, a minute played and the legs exited, ${run.name}`, async ({ page }) => {
    test.setTimeout(120_000)
    await signedInAsAdmin(page)
    await closeTheSessionToday(page)
    await page.setViewportSize(run.viewport)
    await page.goto(`/simulator?date=${DAY}&underlying=NIFTY`)
    await inTheme(page, run.theme)
    await page.getByRole('button', { name: 'Open the day' }).click()
    await expect(page.getByRole('tablist', { name: 'The book' })).toBeVisible()
    const clock = page.getByRole('timer', { name: 'Replay clock' })
    await page.getByRole('button', { name: 'On 15 minutes' }).click()
    await expect(clock).not.toHaveText(/^09:15:00/)
    await sellTheAtmStraddle(page)
    await page.getByRole('tab', { name: 'Positions' }).click()
    await expect(page.getByRole('table', { name: 'Legs' }).getByRole('button', { name: /^Exit leg/ })).toHaveCount(2)
    await expect(page.getByRole('group', { name: 'Max profit' })).toBeVisible()
    await expect(page.getByRole('img', { name: 'Payoff at expiry and today' })).toBeVisible()
    const before = await totalMtm(page)
    const shown = await clock.innerText()
    await page.getByRole('button', { name: 'Autoplay' }).click()
    await expect(clock).not.toHaveText(shown)
    await page.getByRole('button', { name: 'Pause' }).click()
    await page.getByRole('button', { name: 'On one minute' }).click()
    await expect.poll(() => totalMtm(page)).not.toBe(before)
    await page.getByRole('button', { name: 'Exit leg 1' }).click()
    await page.getByRole('button', { name: 'Exit leg 2' }).click()
    await expect(page.getByRole('table', { name: 'Legs' }).getByText('Closed')).toHaveCount(2)
    await expect(page.getByRole('group', { name: 'Realised' })).not.toHaveText(/unknown/)
    await page.getByRole('tab', { name: 'Activity' }).click()
    await expect(page.getByRole('list', { name: 'Activity' }).getByRole('listitem')).toHaveCount(4)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(run.viewport.width)
  })
}
