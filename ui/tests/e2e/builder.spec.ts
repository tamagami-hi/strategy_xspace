import { type Page, expect, test } from '@playwright/test'
import { fromTheMenu, menu, signedInAsAdmin } from './support'

async function openTheBuilder(page: Page) {
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the builder straddle')
  return page.getByRole('navigation', { name: 'Sections' })
}

for (const viewport of [
  { width: 1280, height: 720 },
  { width: 375, height: 667 },
]) {
  test(`the builder's index jumps to each section and marks it done, warned or wrong, at ${viewport.width} wide`, async ({ page }) => {
    await page.setViewportSize(viewport)
    const index = await openTheBuilder(page)
    await expect(index.getByRole('button', { name: 'Parameters, nothing set' })).toBeVisible()

    await index.getByRole('button', { name: 'Execution, has a warning' }).click()
    const execution = page.getByRole('group', { name: 'Execution' })
    await expect(execution).toBeInViewport()
    await expect(execution).toBeFocused()
    await expect(index.getByRole('button', { name: 'Execution, has a warning' })).toHaveAttribute('aria-current', 'location')
    await execution.getByLabel('Slippage, % of premium').fill('0.5')
    await expect(index.getByRole('button', { name: 'Execution, done' })).toBeVisible()

    await index.getByRole('button', { name: 'Filters, done' }).click()
    const filters = page.getByRole('group', { name: 'Filters' })
    await expect(filters).toBeInViewport()
    await filters.getByRole('button', { name: /^More options/ }).click()
    await filters.getByLabel('Excluded dates').fill('2026-02-30')
    await expect(index.getByRole('button', { name: 'Filters, has a problem' })).toBeVisible()
    await filters.getByLabel('Excluded dates').fill('')

    await index.getByRole('button', { name: 'Legs, done' }).click()
    const legs = page.getByRole('group', { name: 'Legs' })
    await expect(legs).toBeInViewport()
    await legs.getByRole('group', { name: 'Leg 1' }).getByLabel('Lots').fill('one')
    await page.getByRole('complementary', { name: 'Summary' }).getByRole('button', { name: 'Validate' }).click()
    await expect(index.getByRole('button', { name: 'Legs, has a problem' })).toBeVisible()
    await expect(page.getByRole('alert')).toContainText('/legs/0/lots')

    await index.getByRole('button', { name: 'Basics and instrument, done' }).click()
    await expect(page.getByRole('group', { name: 'Basics and instrument' })).toBeInViewport()
    await expect(index.getByRole('button', { name: 'Basics and instrument, done' })).toHaveAttribute('aria-current', 'location')
  })
}

test('a saved strategy opens on its definition, in plain words, with its tabs', async ({ page }) => {
  await openTheBuilder(page)
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: 'Run the builder straddle, version 1' })).toBeVisible()
  await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
  await page.getByRole('link', { name: 'the builder straddle' }).first().click()
  await expect(page.getByRole('heading', { name: 'the builder straddle' })).toBeVisible()
  await expect(page.getByText(/^Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY at 09:20\./)).toBeVisible()
  await page.getByRole('tab', { name: 'Versions' }).click()
  await expect(page.getByRole('list', { name: 'Versions' }).getByRole('link', { name: 'Version 1' })).toBeVisible()
  await page.getByRole('tab', { name: 'Runs' }).click()
  await expect(page.getByText('No run of this strategy yet')).toBeVisible()
  await expect(page.getByText('No sweep of this strategy yet')).toBeVisible()
  await page.getByRole('tab', { name: 'Definition' }).click()
  await page.getByRole('button', { name: 'Edit as version 2' }).click()
  await expect(page.getByRole('navigation', { name: 'Sections' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Save as new version' })).toBeVisible()
  await page.getByRole('button', { name: 'More actions' }).click()
  await expect(page.getByRole('menuitem', { name: 'Archive' })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: 'Remove this strategy' })).toBeVisible()
})
