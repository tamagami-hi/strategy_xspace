import { type Browser, type Page, expect, test } from '@playwright/test'
import { fromTheMenu, buildAndRun, closeTheSessionToday, declareParameter, signIn, signedInAsAdmin, rowOfStarted, startedJob, roomForJobs, RUN_JOBS } from './support'

test.describe.configure({ mode: 'serial' })

const UUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/i
const RAW = /[a-z]+_id\b|\b(?:IDX|EQ|FUT|OPT|SFUT|SOPT):(?:NSE|BSE|NFO|BFO):|\{"|":\s?"|registry number/
const BETWEEN_PAGES_MS = 1_500
const THE_DOCUMENT = 'The document as JSON'
const ANALYSED_WITHIN_MS = 90_000
const PLAIN = { username: 'e2e-reader', password: '', chosen: 'a reader picks this phrase' }
const ADMIN_PAGES = [
  '/admin/users',
  '/admin/usage',
  '/admin/audit',
  '/admin/jobs',
  '/admin/market',
  '/admin/storage',
  '/admin/costs',
  '/admin/rates',
  '/admin/holidays',
  '/admin/special-sessions',
  '/admin/costs/splits',
  '/admin/events',
  '/admin/settings',
  '/admin/health',
]
const REMOVED_RUN = '00000000-0000-4000-8000-000000000000'
const PAGES = ['/', '/strategies', '/runs', '/sweeps', '/shared', '/jobs', '/compare']
const found = { run: '', sweep: '', analysis: '', sweepAnalysis: '', strategy: '' }

async function readable(page: Page, where: string) {
  await page.waitForLoadState('networkidle')
  const text = await page.evaluate((shown) => {
    const documents = [...document.querySelectorAll<HTMLElement>(`pre[aria-label="${shown}"]`)]
    documents.forEach((each) => each.style.setProperty('display', 'none'))
    const read = document.body.innerText
    documents.forEach((each) => each.style.removeProperty('display'))
    return read
  }, THE_DOCUMENT)
  const lines = text.split('\n').filter((line) => UUID.test(line) || RAW.test(line))
  expect.soft(lines, `${where} shows an id where a name belongs`).toEqual([])
  for (const table of await page.getByRole('table').all()) {
    const headers = await table.getByRole('columnheader').allTextContents()
    expect.soft(headers, `${where}: a column of raw identifiers`).not.toContain('Security')
  }
}

async function everyTab(page: Page, where: string) {
  await readable(page, where)
  for (const list of await page.getByRole('tablist').all()) {
    for (const tab of await list.getByRole('tab').all()) {
      const name = (await tab.textContent()) ?? ''
      await tab.click()
      await readable(page, `${where}, ${name}`)
    }
  }
}

async function visit(page: Page, path: string) {
  await page.waitForTimeout(BETWEEN_PAGES_MS)
  await page.goto(path)
  await everyTab(page, path)
}

async function asPlain(browser: Browser) {
  const page = await (await browser.newContext()).newPage()
  await signIn(page, { username: PLAIN.username, password: PLAIN.chosen })
  await expect(page.getByRole('button', { name: `Account: ${PLAIN.username}` })).toBeVisible()
  return page
}

async function linkOf(page: Page, row: RegExp) {
  const link = page.getByRole('table', { name: 'Jobs' }).getByRole('row', { name: row }).first().getByRole('link').first()
  return new URL((await link.getAttribute('href')) ?? '', page.url()).pathname
}

test('the admin makes a reader, who runs a strategy, and the admin sweeps one', async ({ page, browser }) => {
  test.setTimeout(240_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await fromTheMenu(page, 'Users')
  const form = page.getByRole('form', { name: 'Create a user' })
  await form.getByLabel('Username').fill(PLAIN.username)
  await form.getByRole('button', { name: 'Create the user' }).click()
  await page.getByRole('alertdialog').getByRole('button').first().click()
  PLAIN.password = (await page.locator('code').textContent()) ?? ''
  const first = await (await browser.newContext()).newPage()
  await signIn(first, PLAIN)
  await first.getByLabel('Current password').fill(PLAIN.password)
  await first.getByLabel('New password', { exact: true }).fill(PLAIN.chosen)
  await first.getByLabel('New password again').fill(PLAIN.chosen)
  await first.getByRole('button', { name: /change/i }).click()
  await expect(first).not.toHaveURL(/\/change-password$/)
  await buildAndRun(first, 'the read straddle')
  found.run = new URL(first.url()).pathname
  await first.getByRole('tab', { name: 'Statistics' }).click()
  await expect(first.getByRole('table', { name: 'Is the edge real in numbers' })).toBeVisible({ timeout: ANALYSED_WITHIN_MS })
  const opened = first.getByRole('link', { name: 'Open this analysis' })
  found.analysis = new URL((await opened.getAttribute('href')) ?? '', first.url()).pathname
  await first.context().close()

  await page.goto('/')
  await fromTheMenu(page, 'New strategy')
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the read sweep')
  await declareParameter(page, 1, 'sl_pct', '25', '20 30')
  await page.getByRole('group', { name: 'Leg 1' }).getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await page.getByRole('group', { name: 'Leg 1' }).getByRole('combobox', { name: 'Stop-loss value: set to' }).selectOption('sl_pct')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await page.getByRole('link', { name: 'Sweep this version instead' }).click()
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await roomForJobs(page, RUN_JOBS)
  const started = startedJob(page, 'sweeps')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const sweep = await rowOfStarted(page, started)
  await expect(sweep).toContainText('done', { timeout: ANALYSED_WITHIN_MS })
  found.sweep = new URL((await sweep.getByRole('link').first().getAttribute('href')) ?? '', page.url()).pathname
  await expect(page.getByRole('table', { name: 'Jobs' }).getByRole('row', { name: /^Analysis .*done/ }).first()).toBeVisible({
    timeout: ANALYSED_WITHIN_MS,
  })
  found.sweepAnalysis = await linkOf(page, /^Analysis .*done/)
})

test('the admin reads every page with names, never ids', async ({ page }) => {
  test.setTimeout(300_000)
  await signedInAsAdmin(page)
  for (const path of [...PAGES, ...ADMIN_PAGES, found.sweep, found.sweepAnalysis, found.analysis, found.run]) {
    await visit(page, path)
  }
  await page.waitForTimeout(BETWEEN_PAGES_MS)
  await page.goto(`/compare?runs=${found.run.split('/').at(-1)},${REMOVED_RUN}`)
  const picked = page.getByRole('group', { name: 'The runs compared' })
  await expect(picked.getByRole('button', { name: 'Remove the read straddle' })).toBeVisible()
  await expect(picked.getByRole('button', { name: 'Remove a run since removed' })).toBeVisible()
  await readable(page, 'compare, a shared and a removed run picked')
  await page.waitForTimeout(BETWEEN_PAGES_MS)
  await page.goto('/admin/users')
  await page.getByRole('link', { name: PLAIN.username, exact: true }).click()
  await readable(page, "the reader's work")
  await page.getByRole('table', { name: 'Strategies' }).getByRole('link').first().click()
  found.strategy = new URL(page.url()).pathname
  await everyTab(page, "the reader's strategy")
})

test('a plain user reads every page of their own with names, never ids', async ({ browser }) => {
  test.setTimeout(240_000)
  const page = await asPlain(browser)
  for (const path of [...PAGES, found.run, found.analysis, found.strategy]) {
    await visit(page, path)
  }
  await page.waitForTimeout(BETWEEN_PAGES_MS)
  await page.goto(found.run)
  await page.getByRole('tab', { name: 'Days' }).click()
  await page.getByRole('cell', { name: '2026-10-28' }).first().click()
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '60x' }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('region', { name: 'Positions and P&L' }).getByRole('listitem').first()).toBeVisible({ timeout: 60_000 })
  await page.getByRole('button', { name: 'Pause' }).click()
  await readable(page, 'the replay with the strategy')
  await page.context().close()
})
