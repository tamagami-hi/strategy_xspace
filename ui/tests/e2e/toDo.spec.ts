import { mkdirSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Page, expect, test } from '@playwright/test'
import { storeNseContracts } from './nseContracts'
import { csrfOf, patiently, signedInAsAdmin } from './support'

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/todo/shots', import.meta.url))
const SPLIT = { symbol: 'INFY', first_day: '2026-10-30', new_shares: 2, old_shares: 1, kind: null, source: 'the end-to-end run', note: '' }
const port = Number(process.env.SSP_E2E_PORT ?? 31450)
const E2E_DATA = fileURLToPath(new URL('../../../target/e2e-data/', import.meta.url))
const RISEN_DAY = '2026-10-29'
const RISEN_LOT = 430
const LOOKED_WITHIN_MS = 90_000
const ROSE = /^The lot of INFY rose in NSE's file of 2026-10-29, and no row explains it\./
const TOLD = 'Confirm the 2-for-1 split or bonus of INFY, first day 2026-10-30'

const THEMES = ['dark', 'light'] as const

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

async function wear(page: Page, theme: (typeof THEMES)[number]) {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
}

async function shot(page: Page, name: string) {
  await page.evaluate(() => document.fonts.ready)
  mkdirSync(SHOTS, { recursive: true })
  await page.screenshot({ path: `${SHOTS}/${name}.png` })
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
  for (const theme of THEMES) {
    await wear(page, theme)
    const list = await openBell(page)
    await expect(list.getByRole('menuitem', { name: TOLD })).toHaveAccessibleDescription('Opens Splits, bonuses and rights')
    await expect(list.getByRole('menuitem').first()).toHaveAccessibleName(TOLD)
    await shot(page, `bell-${theme}`)
    await page.keyboard.press('Escape')
  }
  await (await openBell(page)).getByRole('menuitem', { name: TOLD }).click()
  await expect(page).toHaveURL(/\/admin\/costs\/splits#split-\d+$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Splits, bonuses and rights' })).toBeVisible()
  await expect(page.getByRole('button', { name: `Confirm ${SPLIT.symbol} ${SPLIT.first_day} as a split` })).toBeFocused()

  await page.getByRole('button', { name: `Remove ${SPLIT.symbol} ${SPLIT.first_day}` }).click()
  await page.getByRole('alertdialog', { name: 'Confirm the change' }).getByRole('button', { name: 'Confirm' }).click()
  await expect.poll(() => tasksCounted(page)).toBe(before)
  await expect((await openBell(page)).getByRole('menuitem', { name: TOLD })).toHaveCount(0)
})

test("a lot that rose is told, starts a row's form, and is put away from its page", async ({ page }) => {
  test.setTimeout(150_000)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const database = readFileSync(`${E2E_DATA}${port}.database`, 'utf8').trim()
  storeNseContracts(`${E2E_DATA}${database}-span`, RISEN_DAY, RISEN_LOT)
  await signedInAsAdmin(page)
  await page.goto('/admin/costs/splits')
  const rises = page.getByRole('table', { name: 'Lots that rose, not yet explained' })
  await expect(async () => {
    await page.reload()
    await expect(rises.getByRole('row').nth(1)).toContainText(`${RISEN_DAY}INFY4004302026-10-30`, { timeout: 2_000 })
  }).toPass({ timeout: LOOKED_WITHIN_MS })
  const told = (await openBell(page)).getByRole('menuitem', { name: ROSE })
  await expect(told).toHaveAccessibleDescription('Opens Splits, bonuses and rights')
  await told.click()
  await expect(page).toHaveURL(new RegExp(`#rises-${RISEN_DAY}$`))
  const starting = rises.getByRole('button', { name: `Enter a row for INFY ${RISEN_DAY}` })
  await expect(starting).toBeFocused()
  await starting.click()
  await expect(page.getByLabel('Stock', { exact: true })).toHaveValue('INFY')
  await expect(page.getByLabel('First day at the new price')).toHaveValue('2026-10-30')
  await expect(page.getByLabel('Kind')).toBeFocused()
  await page.getByLabel('Kind').selectOption('rights issue')
  await expect(page.getByLabel('Factor')).toBeVisible()
  for (const theme of THEMES) {
    await wear(page, theme)
    await shot(page, `rises-${theme}`)
  }
  await rises.getByRole('button', { name: `Not a split, rights issue or demerger: INFY ${RISEN_DAY}` }).click()
  await page.getByRole('alertdialog', { name: 'Confirm the change' }).getByRole('button', { name: 'Confirm' }).click()
  await expect(rises).toHaveCount(0)
  await expect((await openBell(page)).getByRole('menuitem', { name: ROSE })).toHaveCount(0)
})
