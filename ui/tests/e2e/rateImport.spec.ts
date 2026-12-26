import { type Page, expect, test } from '@playwright/test'
import { copyFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { csrfOf, signedInAsAdmin, patiently } from './support'

const port = Number(process.env.SSP_E2E_PORT ?? 31450)
const RATES_DIR = fileURLToPath(new URL(`../../../target/e2e-data/${port}.rates/`, import.meta.url))
const FIXTURE = fileURLToPath(new URL('./rates/changes.json', import.meta.url))
const LINE = 'RBI moved the rate to 5.5% from 2025-06-06, and the table has no row from that date.'
const BEFORE = "In the week ended 2025-05-30 RBI's rate was 6%, and the table has no rate in force. Enter this row"
const IMPORTED_WITHIN_MS = 90_000
const ROWS = '/api/v1/admin/risk-free-rates'

async function aLaterRowStands(page: Page) {
  const today = new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata' }).format(new Date())
  const rows: { effective_from: string }[] = (await (await patiently(() => page.request.get(ROWS))).json()).items
  if (rows.some((row) => row.effective_from > '2025-06-06')) {
    return
  }
  const entered = await patiently(async () => page.request.post(ROWS, {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: { effective_from: today, rate_pct: '5.50', note: 'a test value of the end-to-end run, not an RBI repo rate' },
  }))
  expect(entered.status()).toBe(201)
}

test("an import's disagreement is entered from its line and clears", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await aLaterRowStands(page)
  copyFileSync(FIXTURE, `${RATES_DIR}changes.json`)
  await page.goto('/admin/rates')
  const figures = page.getByRole('region', { name: "RBI's figures" })
  await figures.getByRole('button', { name: 'Import now' }).click()
  const dialog = page.getByRole('alertdialog', { name: 'Confirm the change' })
  await expect(dialog).toContainText("Read RBI's figures from the repo-rate folder now")
  await dialog.getByRole('button', { name: 'Confirm' }).click()

  const disagreements = page.getByRole('region', { name: 'Disagreements with RBI' })
  const line = disagreements.getByRole('listitem').filter({ hasText: LINE })
  await expect(line).toBeVisible({ timeout: IMPORTED_WITHIN_MS })
  await expect(figures).toContainText(/Last read .*, no row entered/)
  await expect(disagreements.getByRole('listitem').filter({ hasText: 'In the week ended 2025-06-06' })).toBeVisible()

  await line.getByRole('button', { name: 'Enter this row' }).click()
  const form = page.getByRole('form', { name: 'Enter a rate' })
  await expect(form.getByLabel('From')).toHaveValue('2025-06-06')
  await expect(form.getByLabel('Rate, %')).toHaveValue('5.5')
  await form.getByRole('button', { name: 'Enter the rate' }).click()
  await expect(dialog).toContainText('Enter the repo rate 5.5% from 2025-06-06')
  await dialog.getByRole('button', { name: 'Confirm' }).click()

  await expect(line).toHaveCount(0)
  await expect(disagreements.getByRole('listitem')).toHaveText([BEFORE])
  const entered = page.getByRole('table', { name: 'The RBI repo rate' }).getByRole('row').filter({ hasText: '2025-06-06' })
  await expect(entered).toContainText('Admin: e2e-admin')
  await expect(entered).toContainText("Agrees with RBI's figures")
})
