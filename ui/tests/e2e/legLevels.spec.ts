import { type Page, expect, test } from '@playwright/test'
import { fromTheMenu, menu, signedInAsAdmin } from './support'

const NAME = 'the delta sell'

function leg(page: Page, number: number) {
  return page.getByRole('group', { name: `Leg ${number}`, exact: true })
}

async function onDelta(page: Page, number: number) {
  const row = leg(page, number)
  await row.getByRole('combobox', { name: 'Strike', exact: true }).selectOption('closest_delta')
  await row.getByLabel('Delta', { exact: true }).fill('0.25')
  await row.getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await row.getByRole('combobox', { name: 'Stop-loss', exact: true }).selectOption('delta')
  await row.getByLabel('Stop-loss value', { exact: true }).fill('0.5')
  await row.getByRole('combobox', { name: 'Target', exact: true }).selectOption('delta')
  await row.getByLabel('Target value', { exact: true }).fill('0.05')
  await expect(row.getByRole('group', { name: 'Protect profit' })).toHaveCount(0)
  await expect(row.getByText('A stop on delta does not trail or lock a profit.')).toBeVisible()
}

test('a strategy that stops and targets on delta saves, reads in plain words and opens in the form again', async ({ page }) => {
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(NAME)
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  for (const number of [1, 2]) {
    await onDelta(page, number)
  }
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${NAME}, version 1` })).toBeVisible()
  await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
  await page.getByRole('link', { name: NAME }).first().click()
  await expect(page.getByText(/of delta closest to 0\.25.*A stop at delta 0\.5 and a target at delta 0\.05 on each leg/)).toBeVisible()
  await expect(page.getByText(/cannot show/)).toHaveCount(0)
  await page.getByRole('button', { name: 'Edit as version 2' }).click()
  const row = leg(page, 1)
  await row.getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await expect(row.getByRole('combobox', { name: 'Stop-loss', exact: true })).toHaveValue('delta')
  await expect(row.getByLabel('Target value', { exact: true })).toHaveValue('0.05')
})
