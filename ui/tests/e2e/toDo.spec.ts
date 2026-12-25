import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Page, expect, test } from '@playwright/test'
import { csrfOf, patiently, signedInAsAdmin } from './support'

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/todo/shots', import.meta.url))
const SPLIT = { symbol: 'INFY', first_day: '2026-10-30', new_shares: 2, old_shares: 1, kind: null, source: 'the end-to-end run', note: '' }
const TOLD = 'Confirm the 2-for-1 split or bonus of INFY, first day 2026-10-30'

function bell(page: Page) {
  return page.getByRole('banner').getByRole('button', { name: /^Notifications/ })
}

async function openBell(page: Page) {
  await bell(page).click()
  return page.getByRole('menu', { name: 'Notifications' })
}

async function tasksCounted(page: Page) {
  const name = (await bell(page).getAttribute('aria-label')) ?? ''
  return Number(/(\d+) to do/.exec(name)?.[1] ?? 0)
}

test('the bell tells the admin a split waits, leads to its page, and lets go once it is removed', async ({ page }) => {
  test.setTimeout(60_000)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await signedInAsAdmin(page)
  const before = await tasksCounted(page)
  const headers = { 'X-SSP-CSRF': await csrfOf(page) }
  const entered = await patiently(() => page.request.post('/api/v1/admin/stock-splits', { headers, data: SPLIT }))
  expect(entered.status(), await entered.text()).toBe(201)

  await page.goto('/jobs')
  await expect(bell(page)).toHaveAccessibleName(new RegExp(`^Notifications: ${before + 1} to do`))
  for (const theme of ['dark', 'light'] as const) {
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
    const list = await openBell(page)
    await expect(list.getByRole('menuitem', { name: TOLD })).toHaveAccessibleDescription('Opens Splits and bonuses')
    await expect(list.getByRole('menuitem').first()).toHaveAccessibleName(TOLD)
    await page.evaluate(() => document.fonts.ready)
    mkdirSync(SHOTS, { recursive: true })
    await page.screenshot({ path: `${SHOTS}/bell-${theme}.png` })
    await page.keyboard.press('Escape')
  }
  await (await openBell(page)).getByRole('menuitem', { name: TOLD }).click()
  await expect(page).toHaveURL(/\/admin\/costs\/splits$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Splits and bonuses' })).toBeVisible()

  await page.getByRole('button', { name: `Remove ${SPLIT.symbol} ${SPLIT.first_day}` }).click()
  await page.getByRole('alertdialog', { name: 'Confirm the change' }).getByRole('button', { name: 'Confirm' }).click()
  await expect.poll(() => tasksCounted(page)).toBe(before)
  await expect((await openBell(page)).getByRole('menuitem', { name: TOLD })).toHaveCount(0)
})
