import { type Browser, type Page, expect, test } from '@playwright/test'
import { fromTheMenu, buildAndRun, closeTheSessionToday, menu, signedInAsAdmin, signIn } from './support'

test.describe.configure({ mode: 'serial' })

const PLAIN = { username: 'e2e-plain', password: '', chosen: 'a plain user picks this phrase' }
const STRATEGY = 'the plain straddle'
const PLAIN_GROUPS = ['Dashboard', 'Build', 'Test', 'Activity', 'Account']
const OWN_KINDS = new Set(['Run', 'Analysis'])
const BELOW_THE_RATE_LIMIT_MS = 2_000
let runPath = ''
let strategyPath = ''

async function asPlain(browser: Browser) {
  const page = await (await browser.newContext()).newPage()
  await signIn(page, { username: PLAIN.username, password: PLAIN.chosen })
  await expect(page.getByRole('button', { name: `Account: ${PLAIN.username}` })).toBeVisible()
  return page
}

async function menuGroups(page: Page) {
  return menu(page)
    .getByRole('group')
    .evaluateAll((groups) =>
      groups.map(
        (group) =>
          group.getAttribute('aria-label') ?? document.getElementById(group.getAttribute('aria-labelledby') ?? '')?.textContent ?? '',
      ),
    )
}

test('the admin makes a plain user, who signs in and changes the password', async ({ page, browser }) => {
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await menu(page).getByRole('link', { name: 'Users' }).click()
  const form = page.getByRole('form', { name: 'Create a user' })
  await form.getByLabel('Username').fill(PLAIN.username)
  await form.getByRole('button', { name: 'Create the user' }).click()
  await page.getByRole('alertdialog').getByRole('button').first().click()
  PLAIN.password = (await page.locator('code').textContent()) ?? ''
  expect(PLAIN.password).not.toBe('')

  const plain = await (await browser.newContext()).newPage()
  await signIn(plain, PLAIN)
  await expect(plain).toHaveURL(/\/change-password$/)
  await plain.getByLabel('Current password').fill(PLAIN.password)
  await plain.getByLabel('New password', { exact: true }).fill(PLAIN.chosen)
  await plain.getByLabel('New password again').fill(PLAIN.chosen)
  await plain.getByRole('button', { name: /change/i }).click()
  await expect(plain).not.toHaveURL(/\/change-password$/)
  await plain.context().close()
})

test('a plain user finds their pages in search and no admin page', async ({ browser }) => {
  const page = await asPlain(browser)
  await page.keyboard.press('Control+k')
  const dialog = page.getByRole('dialog', { name: 'Search' })
  const field = dialog.getByRole('combobox', { name: 'Search pages and results' })
  await expect(dialog.getByRole('option', { name: /^Shared with me/ })).toBeVisible()
  for (const name of ['brokerage', 'users', 'service health', 'repo rate']) {
    await field.fill(name)
    await expect(dialog.getByRole('option'), name).toHaveCount(0)
  }
  await field.fill('runs')
  await expect(dialog.getByRole('option', { name: /^Runs/ })).toBeVisible()
  await page.context().close()
})

test('a plain user sees no admin menu, no admin page and no admin reminder', async ({ browser }) => {
  const page = await asPlain(browser)
  await expect(page.getByRole('navigation', { name: 'Pages' })).toBeVisible()
  expect(await menuGroups(page)).toEqual(PLAIN_GROUPS)
  await expect(page.getByRole('link', { name: 'Users', exact: true })).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'Brokerage plans', exact: true })).toHaveCount(0)
  await expect(page.getByText(/repo rate/)).toHaveCount(0)
  await expect(page.getByText(/lot refresh/i)).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'Service health' })).toHaveCount(0)
  for (const path of ['/admin/users', '/admin/costs', '/admin/health']) {
    await page.waitForTimeout(BELOW_THE_RATE_LIMIT_MS)
    await page.goto(path)
    await expect(page, path).toHaveURL(/\/$/)
    await expect(page.getByRole('heading', { level: 1, name: 'Home' })).toBeVisible()
  }
  await page.context().close()
})

test('a plain user runs a strategy of their own, and the jobs list holds only their work', async ({ browser }) => {
  test.setTimeout(120_000)
  const page = await asPlain(browser)
  await buildAndRun(page, STRATEGY)
  runPath = new URL(page.url()).pathname
  await fromTheMenu(page, 'Jobs')
  const rows = page.getByRole('table', { name: 'Jobs' }).getByRole('row')
  await expect(rows.nth(1)).toBeVisible()
  const kinds = await Promise.all(
    (await rows.all()).slice(1).map(async (row) => (await row.getByRole('cell').first().textContent()) ?? ''),
  )
  expect(kinds.length).toBeGreaterThan(0)
  expect(kinds.filter((kind) => !OWN_KINDS.has(kind))).toEqual([])
  await page.context().close()
})

test('on their own run a plain user has every owner control', async ({ browser }) => {
  const page = await asPlain(browser)
  await page.goto(runPath)
  await expect(page.getByText("The base view: the strategy's own filters and slippage percentage")).toBeVisible()
  await expect(page.getByText(/read-only/)).toHaveCount(0)
  await page.getByRole('button', { name: 'Adjust' }).click()
  const adjust = page.getByRole('dialog', { name: 'Adjust the result' })
  await expect(adjust.getByRole('button', { name: 'Apply' })).toBeVisible()
  await adjust.getByRole('button', { name: 'Close' }).click()
  await page.getByRole('button', { name: 'Share' }).click()
  await expect(
    page.getByRole('dialog', { name: 'Share the run' }).getByRole('button', { name: 'Share with them' }),
  ).toBeVisible()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'More actions' }).click()
  await expect(page.getByRole('menuitem', { name: 'Delete this run' })).toBeVisible()
  await page.keyboard.press('Escape')
  await page.getByRole('tab', { name: 'Trades' }).click()
  await expect(
    page.getByRole('region', { name: 'Trades' }).getByRole('button', { name: 'Keep as adjustment' }),
  ).toBeVisible()
  await page.getByRole('tab', { name: 'Statistics' }).click()
  await page.getByRole('region', { name: 'Statistics' }).getByRole('button', { name: 'Another analysis' }).click()
  await expect(
    page.getByRole('dialog', { name: 'Another analysis' }).getByRole('button', { name: 'Request the analysis' }),
  ).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('alert')).toHaveCount(0)
  await page.context().close()
})

test('on their own strategy a plain user has every owner control', async ({ browser }) => {
  const page = await asPlain(browser)
  await fromTheMenu(page, 'Strategies')
  await page.getByRole('link', { name: STRATEGY }).first().click()
  await expect(page.getByRole('heading', { level: 1, name: STRATEGY })).toBeVisible()
  strategyPath = new URL(page.url()).pathname
  await expect(page.getByText(/read-only/)).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'Set up a run' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Edit as version 2' })).toBeVisible()
  await page.getByRole('button', { name: 'More actions' }).click()
  await expect(page.getByRole('menuitem', { name: 'Archive' })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: 'Delete' })).toBeVisible()
  await page.keyboard.press('Escape')
  await page.getByRole('tab', { name: 'Sharing' }).click()
  await expect(
    page.getByRole('group', { name: 'Give a copy' }).getByRole('button', { name: 'Give a copy' }),
  ).toBeVisible()
  await page.getByRole('tab', { name: 'Hold-out' }).click()
  await expect(page.getByRole('button', { name: 'Lock a hold-out' })).toBeVisible()
  await page.context().close()
})

test("the admin reads the plain user's run and strategy read-only, with the owner named", async ({ page }) => {
  await signedInAsAdmin(page)
  await menu(page).getByRole('link', { name: 'Users' }).click()
  await page.getByRole('link', { name: PLAIN.username, exact: true }).click()
  await expect(page.getByRole('heading', { name: `The work of ${PLAIN.username}` })).toBeVisible()
  await page
    .getByRole('table', { name: 'Runs' })
    .getByRole('link', { name: new RegExp(STRATEGY) })
    .first()
    .click()
  await expect(page).toHaveURL(new RegExp(`${runPath}$`))
  await expect(page.getByText(`Opened as the admin, read-only: this is ${PLAIN.username}'s run`)).toBeVisible()
  await expect(page.getByRole('group', { name: 'Net P&L' })).toBeVisible()
  for (const name of ['Adjust', 'Share', 'More actions']) {
    await expect(page.getByRole('button', { name, exact: true })).toHaveCount(0)
  }
  await page.getByRole('tab', { name: 'Trades' }).click()
  await expect(page.getByRole('region', { name: 'Trades' }).getByRole('row').nth(1)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Keep as adjustment' })).toHaveCount(0)
  await page.getByRole('tab', { name: 'Statistics' }).click()
  await expect(page.getByRole('region', { name: 'Statistics' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Another analysis' })).toHaveCount(0)

  await page.goBack()
  await page.getByRole('table', { name: 'Strategies' }).getByRole('link', { name: STRATEGY }).click()
  await expect(page).toHaveURL(new RegExp(`${strategyPath}$`))
  await expect(page.getByText(`Opened as the admin, read-only: this is ${PLAIN.username}'s strategy`)).toBeVisible()
  for (const name of ['More actions', 'Edit as version 2']) {
    await expect(page.getByRole('button', { name })).toHaveCount(0)
  }
  await expect(page.getByRole('link', { name: 'Set up a run' })).toHaveCount(0)
  await page.getByRole('tab', { name: 'Sharing' }).click()
  await expect(page.getByText('Only its owner gives copies.')).toBeVisible()
  await page.getByRole('tab', { name: 'Hold-out' }).click()
  await expect(page.getByRole('button', { name: 'Lock a hold-out' })).toHaveCount(0)
})

test('the admin opening the run and the strategy by their addresses sees the owner named', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.goto(runPath)
  await expect(page.getByText(`Opened as the admin, read-only: this is ${PLAIN.username}'s run`)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Adjust', exact: true })).toHaveCount(0)
  await page.waitForTimeout(BELOW_THE_RATE_LIMIT_MS)
  await page.goto(strategyPath)
  await expect(page.getByText(`Opened as the admin, read-only: this is ${PLAIN.username}'s strategy`)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Edit as version 2' })).toHaveCount(0)
})
