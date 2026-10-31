import { type Page, expect, test } from '@playwright/test'

const ADMIN = { username: 'e2e-admin', password: 'the end-to-end admin password' }

async function signIn(page: Page) {
  await page.goto('/')
  await expect(page).toHaveURL(/\/login$/)
  await page.getByLabel('Username').fill(ADMIN.username)
  await page.getByLabel('Password').fill(ADMIN.password)
  await page.getByRole('button', { name: 'Sign in' }).click()
  await expect(page.getByRole('button', { name: 'Sign out' })).toBeVisible()
}

async function closeTheSessionToday(page: Page) {
  const status = await (await page.request.get('/api/v1/market/status')).json()
  if (!status.session_open) {
    return
  }
  const me = await (await page.request.get('/api/v1/auth/me')).json()
  const today = new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata' }).format(new Date())
  for (const exchange of ['NSE', 'BSE']) {
    const added = await page.request.post('/api/v1/admin/holidays', {
      headers: { 'X-SSP-CSRF': me.csrf_token },
      data: { date: today, exchange, description: 'the end-to-end run', source: 'e2e' },
    })
    expect(added.status()).toBe(201)
  }
}

async function tile(page: Page, name: string) {
  return (await page.getByRole('group', { name }).locator('strong').textContent()) ?? ''
}

test('sign in, build the straddle, run it, read its trades, and adjust it with no new run', async ({ page }) => {
  test.setTimeout(120_000)
  await signIn(page)
  await closeTheSessionToday(page)
  await page.getByRole('link', { name: 'New strategy' }).click()
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await expect(page.getByRole('radio', { name: 'INDIAVIX' })).toBeDisabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the e2e straddle')
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await page.getByRole('button', { name: 'Validate' }).click()
  await expect(page.getByText('The document is valid.')).toBeVisible()
  await page.getByRole('button', { name: 'Save as version 1' }).click()

  await expect(page.getByRole('heading', { name: 'Run the e2e straddle, version 1' })).toBeVisible()
  await expect(page.getByLabel('From', { exact: true })).toHaveValue('2026-10-19')
  await expect(page.getByLabel('To', { exact: true })).toHaveValue('2026-10-28')
  await page.getByRole('button', { name: 'Start' }).click()

  await expect(page).toHaveURL(/\/jobs$/)
  await expect(page.getByRole('row', { name: 'Run done' })).toBeVisible({ timeout: 60_000 })
  const runs = await page.getByRole('row', { name: /^Run / }).count()
  await page.getByRole('link', { name: 'Results' }).click()

  await expect(page.getByText("The base view: the strategy's own filters and slippage percentage")).toBeVisible()
  await expect(page.getByRole('group', { name: 'Net P&L' })).toContainText('excl. brokerage')
  const trades = page.getByRole('region', { name: 'Trades' })
  await expect(trades.getByRole('row')).not.toHaveCount(1)
  await expect(trades.getByRole('cell', { name: 'time_exit' }).first()).toBeVisible()
  const baseNet = await tile(page, 'Net P&L')
  const baseTrades = await tile(page, 'Trades')

  await page.getByLabel('Slippage %', { exact: true }).fill('1.5')
  await page.getByLabel('VIX rule').selectOption('above')
  await page.getByLabel('India VIX').fill('15')
  await page.getByRole('button', { name: 'Apply' }).click()
  await expect(page.getByText('An adjustment: slippage 1.5%; VIX above 15.00; every DTE; every weekday')).toBeVisible()
  await expect(page.getByText(/Recorded one more trial of the strategy's family: \d+ trials/)).toBeVisible()
  await expect.poll(() => tile(page, 'Net P&L')).not.toBe(baseNet)
  expect(await tile(page, 'Trades')).not.toBe(baseTrades)

  await page.getByRole('link', { name: 'Jobs' }).click()
  await expect(page.getByRole('row', { name: /^Analysis / }).first()).toBeVisible()
  expect(await page.getByRole('row', { name: /^Run / }).count()).toBe(runs)
})
