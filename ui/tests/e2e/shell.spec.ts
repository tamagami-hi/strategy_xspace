import { type Page, expect, test } from '@playwright/test'
import { menu, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const STRATEGY = 'the searched straddle'
const SIZES = [{ name: '1280 wide', width: 1280, height: 800 }] as const
const THEMES = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const

async function openSearch(page: Page, byKeys: boolean) {
  if (byKeys) {
    await page.keyboard.press('Control+k')
  } else {
    await page.getByRole('button', { name: 'Search' }).click()
  }
  const dialog = page.getByRole('dialog', { name: 'Search' })
  await expect(dialog).toBeVisible()
  return dialog
}

function backgroundOf(page: Page) {
  return page.evaluate(() => getComputedStyle(document.body).backgroundColor)
}

test('a strategy to search for is saved', async ({ page }) => {
  await signedInAsAdmin(page)
  await menu(page).getByRole('link', { name: 'New strategy' }).click()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(STRATEGY)
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${STRATEGY}, version 1` })).toBeVisible()
})

for (const size of SIZES) {
  test(`search finds a page and a strategy by name and opens each, at ${size.name}`, async ({ page }) => {
    await page.setViewportSize(size)
    await signedInAsAdmin(page)
    let dialog = await openSearch(page, true)
    await dialog.getByRole('combobox', { name: 'Search pages and results' }).fill('brokerage')
    await expect(dialog.getByRole('option')).toHaveText(['Brokerage plansCosts and rates'])
    await page.keyboard.press('Enter')
    await expect(page).toHaveURL(/\/admin\/costs\/plans$/)
    await expect(page.getByRole('heading', { level: 1, name: 'Brokerage plans' })).toBeVisible()
    dialog = await openSearch(page, false)
    await dialog.getByRole('combobox', { name: 'Search pages and results' }).fill('searched')
    await dialog.getByRole('option', { name: new RegExp(STRATEGY) }).click()
    await expect(page).toHaveURL(/\/strategies\/[^/]+$/)
    await expect(page.getByRole('heading', { level: 1, name: STRATEGY })).toBeVisible()
    await expect(page.getByRole('dialog', { name: 'Search' })).toHaveCount(0)
  })

  test(`the breadcrumbs lead back to the list above a page, at ${size.name}`, async ({ page }) => {
    await page.setViewportSize(size)
    await signedInAsAdmin(page)
    await page.goto('/admin/users')
    const crumbs = page.getByRole('navigation', { name: 'Breadcrumb' })
    await expect(crumbs.getByRole('link', { name: 'People' })).toBeVisible()
    await expect(crumbs.getByText('Admin', { exact: true })).toBeVisible()
    await page.goto('/runs/new')
    await crumbs.getByRole('link', { name: 'Runs' }).click()
    await expect(page).toHaveURL(/\/runs$/)
    await expect(crumbs).toHaveCount(0)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(size.width)
  })

  test(`the two themes switch, are remembered and use UI-2's page colour and fonts, at ${size.name}`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.emulateMedia({ colorScheme: 'light' })
    await signedInAsAdmin(page)
    expect(await backgroundOf(page)).toBe(THEMES.light)
    const theme = page.getByRole('banner').getByLabel('Theme')
    await theme.selectOption('dark')
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
    expect(await backgroundOf(page)).toBe(THEMES.dark)
    await page.reload()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
    expect(await backgroundOf(page)).toBe(THEMES.dark)
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    const fonts = await page.evaluate(async () => {
      await document.fonts.ready
      const title = getComputedStyle(document.querySelector('h1') as Element).fontFamily
      return {
        title,
        body: getComputedStyle(document.body).fontFamily,
        loaded: await Promise.all(
          ['600 1rem "Space Grotesk"', '400 1rem Inter', '400 1rem "IBM Plex Mono"'].map(
            async (face) => (await document.fonts.load(face, 'StrategySpace ₹1,234')).length > 0 && document.fonts.check(face),
          ),
        ),
      }
    })
    expect(fonts.title).toMatch(/^"Space Grotesk"/)
    expect(fonts.body).toMatch(/^Inter/)
    expect(fonts.loaded).toEqual([true, true, true])
    await theme.selectOption('system')
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /./)
    await page.emulateMedia({ colorScheme: 'dark' })
    expect(await backgroundOf(page)).toBe(THEMES.dark)
  })
}
