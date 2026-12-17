import { type Locator, type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const STEPS_TO_THE_NEXT_PRICES = 3
const PAST_THE_NEXT_PRICES = /^10:(1[1-9]|[2-5]\d):/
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
  test(`a day is opened, a straddle sold, played on to the next prices and the legs exited, ${run.name}`, async ({ page }) => {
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
    for (let step = 0; step < STEPS_TO_THE_NEXT_PRICES; step += 1) {
      const at = await clock.innerText()
      await page.getByRole('button', { name: 'On 15 minutes' }).click()
      await expect(clock).not.toHaveText(at)
    }
    await expect(clock).toHaveText(PAST_THE_NEXT_PRICES)
    await expect.poll(() => totalMtm(page)).not.toBe(before)
    await page.getByRole('button', { name: 'Exit leg 1' }).click()
    await page.getByRole('button', { name: 'Exit leg 2' }).click()
    await expect(page.getByRole('table', { name: 'Legs' }).getByText('Closed')).toHaveCount(2)
    await expect(page.getByRole('group', { name: 'Realised', exact: true })).not.toHaveText(/unknown/)
    await page.getByRole('tab', { name: 'Activity' }).click()
    await expect(page.getByRole('list', { name: 'Activity' }).getByRole('listitem')).toHaveCount(4)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(run.viewport.width)
  })
}

async function filledIn(button: Locator, colour: string) {
  return button.evaluate((pressed, token) => {
    const probe = document.createElement('span')
    probe.style.backgroundColor = `var(${token})`
    document.body.append(probe)
    const wanted = getComputedStyle(probe).backgroundColor
    probe.remove()
    return getComputedStyle(pressed).backgroundColor === wanted
  }, colour)
}

test('a strike bought with B fills B in its colour, and B pressed again undoes the leg, leaving the book empty', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.setViewportSize(DESKTOP)
  await page.goto(`/simulator?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Open the day' }).click()
  await expect(page.getByRole('tablist', { name: 'The book' })).toBeVisible()
  await page.getByRole('button', { name: 'On 15 minutes' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).not.toHaveText(/^09:15:00/)
  const chain = page.getByRole('table', { name: 'Option chain' })
  const atm = chain.locator('tr[data-atm="true"]').getByRole('button', { name: /^Buy .* CE$/ })
  await expect(atm).toHaveAttribute('aria-pressed', 'false')
  await atm.click()
  const fill = await page.getByRole('status', { name: 'The last fill' }).innerText()
  const strike = /NIFTY ([\d,]+) CE/.exec(fill)?.[1]
  const buy = chain.getByRole('button', { name: `Buy ${strike} CE`, exact: true })
  await expect(buy).toHaveAttribute('aria-pressed', 'true')
  await expect.poll(() => filledIn(buy, '--color-gain')).toBe(true)
  await buy.click()
  await expect(buy).toHaveAttribute('aria-pressed', 'false')
  await page.getByRole('tab', { name: 'Positions' }).click()
  await expect(page.getByText('No leg placed yet', { exact: true })).toBeVisible()
  await expect(page.getByRole('table', { name: 'Legs' })).toHaveCount(0)
  await page.getByRole('tab', { name: 'Activity' }).click()
  await expect(page.getByText('Nothing traded yet')).toBeVisible()
})
