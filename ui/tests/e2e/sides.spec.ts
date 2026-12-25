import { type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, fromTheMenu, signedInAsAdmin, startTheRun } from './support'

const SPIKE = 'spike("atm_iv", param("w"), 20, 5m).up >= param("k")'
const EXIT = 'straddle("atm") crosses_above 1.02 * ema(straddle("atm"), param("n"))'

async function parameter(page: Page, number: number, name: string, value: string) {
  await page.getByRole('button', { name: 'Add a parameter' }).click()
  const declared = page.getByRole('group', { name: `Parameter ${number}` })
  await declared.getByLabel('Parameter name').fill(name)
  await declared.getByLabel('Value', { exact: true }).fill(value)
}

async function side(page: Page, number: number, expr: string, leg: string) {
  const each = page.getByRole('group', { name: `Side ${number}`, exact: true })
  await each.getByLabel(`Side ${number} expression`).fill(expr)
  await each.getByRole('group', { name: `Side ${number} opens` }).getByLabel(leg).check()
}

test('a strategy with a side for the put credit and one for the call credit saves, validates and runs', async ({ page }) => {
  test.setTimeout(150_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the e2e one book')
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await parameter(page, 1, 'w', '5m')
  await parameter(page, 2, 'k', '2')
  await parameter(page, 3, 'n', '3300')

  const entry = page.getByRole('group', { name: 'Entry', exact: true })
  await entry.getByRole('radio', { name: 'Sides, each its own expression' }).check()
  await side(page, 1, `${SPIKE} and spot < ago(spot, 15m)`, 'pe_short')
  await side(page, 2, `${SPIKE} and spot > ago(spot, 15m)`, 'ce_short')
  await entry.getByLabel('Entries a day, at most', { exact: true }).fill('1')
  await entry.getByRole('button', { name: 'More about what an expression reads' }).click()
  await expect(entry.getByText(/straddle_vwap\(ref\)/)).toBeVisible()
  const timing = page.getByRole('group', { name: 'Timing' })
  await timing.getByLabel('To', { exact: true }).fill('15:00:00')
  await page.getByRole('button', { name: 'Add an exit condition' }).click()
  await page.getByLabel('Exit condition 1').fill(EXIT)

  await page.getByRole('complementary', { name: 'Summary' }).getByRole('button', { name: 'Validate' }).click()
  await expect(page.getByText('The document is valid.')).toBeVisible()
  await expect(page.getByText(/opening pe_short when spike.*, or ce_short when spike/)).toBeVisible()
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: 'Run the e2e one book, version 1' })).toBeVisible()
  await startTheRun(page)
  await expect(page.getByRole('group', { name: 'Net profit' })).toBeVisible()

  await fromTheMenu(page, 'Strategies')
  await page.getByRole('link', { name: 'the e2e one book' }).first().click()
  await page.getByRole('tab', { name: 'Definition' }).click()
  await page.getByRole('button', { name: 'Edit as version 2' }).click()
  const reopened = page.getByRole('group', { name: 'Entry', exact: true })
  await expect(reopened.getByRole('radio', { name: 'Sides, each its own expression' })).toBeChecked()
  for (const [number, expr, leg] of [
    [1, `${SPIKE} and spot < ago(spot, 15m)`, 'pe_short'],
    [2, `${SPIKE} and spot > ago(spot, 15m)`, 'ce_short'],
  ] as const) {
    const each = page.getByRole('group', { name: `Side ${number}`, exact: true })
    await expect(each.getByLabel(`Side ${number} expression`)).toHaveValue(expr)
    await expect(each.getByRole('group', { name: `Side ${number} opens` }).getByLabel(leg)).toBeChecked()
  }
  await expect(reopened.getByLabel('Entries a day, at most', { exact: true })).toHaveValue('1')
})
