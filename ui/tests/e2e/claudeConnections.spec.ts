import { type Browser, type Page, expect, test } from '@playwright/test'
import { csrfOf, menu, patiently, signIn, signedInAsAdmin } from './support'

const CLAUDE_USER = { username: 'claude-reader', password: '', chosen: 'the claude reader password' }
const CLIENT_ID = 'journey-laptop.access'
const THEMES = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const

async function userExists(browser: Browser) {
  const context = await browser.newContext()
  const page = await context.newPage()
  await signedInAsAdmin(page)
  const csrf = await csrfOf(page)
  const made = await patiently(() =>
    page.request.post('/api/v1/admin/users', { headers: { 'X-SSP-CSRF': csrf }, data: { username: CLAUDE_USER.username } }),
  )
  expect(made.status()).toBe(201)
  CLAUDE_USER.password = ((await made.json()) as { one_time_password: string }).one_time_password
  await context.close()
  const own = await (await browser.newContext()).newPage()
  await signIn(own, CLAUDE_USER)
  await expect(own).toHaveURL(/\/change-password$/)
  const changed = await patiently(async () =>
    own.request.post('/api/v1/auth/change-password', {
      headers: { 'X-SSP-CSRF': await csrfOf(own) },
      data: { current_password: CLAUDE_USER.password, new_password: CLAUDE_USER.chosen },
    }),
  )
  expect(changed.ok()).toBe(true)
  CLAUDE_USER.password = CLAUDE_USER.chosen
  await own.goto('/')
  await expect(own.getByRole('button', { name: `Account: ${CLAUDE_USER.username}` })).toBeVisible()
  return own
}

async function mcpCall(page: Page) {
  return page.request.post('/api/mcp', {
    headers: {
      'cf-access-client-id': CLIENT_ID,
      accept: 'application/json, text/event-stream',
      'mcp-protocol-version': '2025-11-25',
    },
    data: {
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'journey', version: '1' } },
    },
  })
}

async function confirm(page: Page, words: RegExp) {
  const dialog = page.getByRole('alertdialog', { name: 'Confirm the change' })
  await expect(dialog).toContainText(words)
  await dialog.getByRole('button', { name: 'Confirm' }).click()
}

test('the admin connects Claude for a user, sees it used, revokes it, and a user has no such page', async ({ browser }) => {
  test.setTimeout(120_000)
  const user = await userExists(browser)
  await expect(menu(user).getByRole('link', { name: 'Claude connections' })).toHaveCount(0)
  await user.context().close()
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 900 } })).newPage()
  await signedInAsAdmin(page)
  await menu(page).getByRole('link', { name: 'Claude connections' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Claude connections' })).toBeVisible()
  await expect(page.getByText('No connection is added yet')).toBeVisible()
  await page.getByRole('button', { name: 'Let Claude connect' }).click()
  await confirm(page, /Let Claude connect/)
  await expect(page.getByText(/Claude may connect: on\./)).toBeVisible()
  const form = page.getByRole('form', { name: 'Add a connection' })
  await form.getByLabel('Name').fill('Journey laptop')
  await form.getByLabel('User').selectOption({ label: CLAUDE_USER.username })
  await form.getByLabel('Client ID').fill(CLIENT_ID)
  await form.getByRole('button', { name: 'Add the connection' }).click()
  await expect(page.getByText(/claude mcp add-json/)).toContainText(`"CF-Access-Client-Id":"${CLIENT_ID}"`)
  const row = page.getByRole('row').filter({ has: page.getByRole('link', { name: 'Journey laptop' }) })
  await expect(row).toContainText('never')
  expect((await mcpCall(page)).status()).toBe(200)
  await page.reload()
  await expect(row).not.toContainText('never')
  await expect(row).toContainText('127.0.0.1')
  for (const theme of Object.keys(THEMES) as (keyof typeof THEMES)[]) {
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
    expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe(THEMES[theme])
    await expect(page.getByRole('alert')).toHaveCount(0)
  }
  await row.getByRole('button', { name: 'Revoke Journey laptop' }).click()
  await confirm(page, /Revoke Journey laptop/)
  await expect(page.getByRole('link', { name: 'Journey laptop' })).toHaveCount(0)
  const refused = await mcpCall(page)
  expect(refused.status()).toBe(403)
  expect(((await refused.json()) as { error: { code: string } }).error.code).toBe('mcp_unknown_client')
  await page.reload()
  await page.getByLabel('Show revoked').check()
  await expect(row).toContainText('the connection was revoked')
})
