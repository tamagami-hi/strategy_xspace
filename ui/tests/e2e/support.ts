import { type Browser, type Page, expect } from '@playwright/test'

export const ADMIN = { username: 'e2e-admin', password: 'the end-to-end admin password' }
export const SECOND_ORIGIN = 'http://127.0.0.1:31451'
export const SECOND_EMAIL = 'second@strategyspace.test'

export async function signIn(page: Page, who: { username: string; password: string } = ADMIN) {
  await page.goto('/')
  await expect(page).toHaveURL(/\/login$/)
  await page.getByLabel('Username').fill(who.username)
  await page.getByLabel('Password').fill(who.password)
  await page.getByRole('button', { name: 'Sign in' }).click()
}

export async function signedInAsAdmin(page: Page) {
  await signIn(page)
  await expect(page.getByRole('button', { name: 'Sign out' })).toBeVisible()
}

export async function csrfOf(page: Page) {
  return (await (await page.request.get('/api/v1/auth/me')).json()).csrf_token as string
}

export async function closeTheSessionToday(page: Page) {
  const status = await (await page.request.get('/api/v1/market/status')).json()
  if (!status.session_open) {
    return
  }
  const csrf = await csrfOf(page)
  const today = new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata' }).format(new Date())
  for (const exchange of ['NSE', 'BSE']) {
    const added = await page.request.post('/api/v1/admin/holidays', {
      headers: { 'X-SSP-CSRF': csrf },
      data: { date: today, exchange, description: 'the end-to-end run', source: 'e2e' },
    })
    expect(added.status()).toBe(201)
  }
}

export async function tile(page: Page, name: string) {
  return (await page.getByRole('group', { name }).locator('strong').textContent()) ?? ''
}

export async function secondPage(browser: Browser) {
  const context = await browser.newContext({ baseURL: SECOND_ORIGIN })
  return context.newPage()
}

export async function declareParameter(page: Page, number: number, name: string, value: string, values: string) {
  await page.getByRole('button', { name: 'Add a parameter' }).click()
  const parameter = page.getByRole('group', { name: `Parameter ${number}` })
  await parameter.getByLabel('Parameter name').fill(name)
  await parameter.getByLabel('Value', { exact: true }).fill(value)
  await parameter.getByRole('combobox', { name: 'Sweep' }).selectOption('values')
  await parameter.getByLabel('Sweep values').fill(values)
}

export async function buildAndRun(page: Page, name: string) {
  await page.getByRole('link', { name: 'New strategy' }).click()
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(name)
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${name}, version 1` })).toBeVisible()
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const newest = page.getByRole('row', { name: /^Run / }).first()
  await expect(newest).toContainText('done', { timeout: 60_000 })
  await newest.getByRole('link', { name: 'Results' }).click()
  await expect(page.getByText("The base view: the strategy's own filters and slippage percentage")).toBeVisible()
}
