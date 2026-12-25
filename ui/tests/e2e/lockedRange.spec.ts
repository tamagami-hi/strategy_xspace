import { type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { ADMIN, csrfOf, patiently, savedStraddle, signedInAsAdmin } from './support'

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/locked/shots', import.meta.url))
const NAME = 'the straddle with a held copy'
const LOCKED = { from_date: '2026-10-27', to_date: '2026-10-28' }
const NOTE = `These dates touch the locked hold-out of your strategy “${NAME} (copy)”, 2026-10-27 to 2026-10-28, in the same family of copies. Choose dates clear of it, or spend it first.`

async function posted<T>(page: Page, path: string, data: object): Promise<T> {
  const headers = { 'X-SSP-CSRF': await csrfOf(page) }
  const answer = await patiently(() => page.request.post(path, { headers, data }))
  expect(answer.status(), await answer.text()).toBe(201)
  return (await answer.json()) as T
}

async function shot(page: Page, name: string, theme: 'dark' | 'light') {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
  await page.evaluate(() => document.fonts.ready)
  mkdirSync(SHOTS, { recursive: true })
  await page.screenshot({ path: `${SHOTS}/${name}-${theme}.png` })
}

test('both setups name the locked hold-out under the dates before Start, and let go once the dates are clear', async ({ page }) => {
  test.setTimeout(60_000)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await signedInAsAdmin(page)
  await savedStraddle(page, NAME)
  const strategy = new URL(page.url()).searchParams.get('strategy')
  const copy = await posted<{ strategy_id: string }>(page, `/api/v1/strategies/${strategy}/copy`, { grantee_username: ADMIN.username })
  await posted(page, `/api/v1/strategies/${copy.strategy_id}/holdout`, LOCKED)

  for (const [path, name] of [['/runs/new', 'run'], ['/sweeps/new', 'sweep']]) {
    await page.goto(`${path}?strategy=${strategy}&version=1`)
    const range = page.getByRole('group', { name: 'The range' })
    await expect(range.getByText(NOTE)).toBeVisible()
    await expect(page.getByRole('button', { name: 'The range, has a problem' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Start' })).toBeDisabled()
    for (const theme of ['dark', 'light'] as const) {
      await range.scrollIntoViewIfNeeded()
      await shot(page, name, theme)
    }
    await page.getByLabel('To', { exact: true }).fill('2026-10-26')
    await expect(page.getByText(NOTE)).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'The range, done' })).toBeVisible()
  }
  await page.goto(`/runs/new?strategy=${strategy}&version=1`)
  await page.getByLabel('To', { exact: true }).fill('2026-10-26')
  await expect(page.getByRole('button', { name: 'Start' })).toBeEnabled()
})
