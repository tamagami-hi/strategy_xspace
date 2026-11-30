import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, roomForJobs, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const STRATEGY = 'the home straddle'
const RUN_JOBS = 4
const SIZES = [
  { name: '1280 wide', width: 1280, height: 800 },
  { name: '375 wide', width: 375, height: 812 },
] as const
const CARDS = ['Your latest result', 'Data and market', 'Recent results', 'Activity', 'Strategies', 'Admin']

async function keepsToTheScreen(page: Page, width: number, where: string) {
  await page.waitForLoadState('networkidle')
  expect(await page.evaluate(() => document.documentElement.scrollWidth), where).toBeLessThanOrEqual(width)
}

test('a finished run to lead the home', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await roomForJobs(page, RUN_JOBS)
  await buildAndRun(page, STRATEGY)
})

for (const size of SIZES) {
  test(`at ${size.name} the home shows every card from what the routes serve, each linking to its page`, async ({
    page,
  }) => {
    await page.setViewportSize(size)
    await signedInAsAdmin(page)
    await expect(page.getByRole('heading', { level: 1, name: 'Home' })).toBeVisible()
    for (const name of CARDS) {
      await expect(page.getByRole('region', { name }), name).toBeVisible()
    }
    const hero = page.getByRole('region', { name: 'Your latest result' })
    await expect(hero.getByRole('group', { name: 'Net P&L' })).toBeVisible()
    await expect(hero.getByRole('link', { name: 'Open the result' })).toHaveAttribute('href', /^\/runs\/[^/]+$/)
    const recent = page.getByRole('table', { name: 'Recent results' })
    await expect(recent.getByRole('link', { name: STRATEGY }).first()).toBeVisible()
    const strategies = page.getByRole('list', { name: 'Changed most recently' })
    await expect(strategies.getByRole('link', { name: `New run of ${STRATEGY}` })).toHaveAttribute(
      'href',
      /^\/runs\/new\?strategy=.+&version=1$/,
    )
    await expect(page.getByRole('region', { name: 'Data and market' })).toContainText('Newest archived day')
    await expect(page.getByRole('region', { name: 'Admin' })).toContainText('Service')
    await keepsToTheScreen(page, size.width, `the home at ${size.name}`)
    await page.getByRole('region', { name: 'Activity' }).getByRole('link', { name: 'Jobs', exact: true }).click()
    await expect(page).toHaveURL(/\/jobs$/)
  })

  test(`at ${size.name} the analyses list holds the run's analysis and opens it`, async ({ page }) => {
    await page.setViewportSize(size)
    await signedInAsAdmin(page)
    await page.goto('/analyses')
    await expect(page.getByRole('heading', { level: 1, name: 'Analyses' })).toBeVisible()
    const table = page.getByRole('table', { name: 'Analyses' })
    const ofTheRun = table.getByRole('row').filter({ hasText: STRATEGY })
    const row = ofTheRun.filter({ hasText: 'The full suite' }).first()
    await expect(row).toBeVisible()
    await expect(ofTheRun.filter({ hasText: 'Margin' }).first()).toContainText('the base view')
    await expect(row).toContainText('you')
    await keepsToTheScreen(page, size.width, `the analyses list at ${size.name}`)
    await row.getByRole('link', { name: 'The full suite' }).click()
    await expect(page).toHaveURL(/\/analyses\/[^/]+$/)
    await expect(page.getByRole('heading', { level: 1, name: 'Analysis: the full suite' })).toBeVisible()
  })
}
