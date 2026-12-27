import { expect, test } from '@playwright/test'
import { noRateIsEntered } from './serverDatabase'
import { ADMIN, buildAndRun, closeTheSessionToday, csrfOf, fromTheMenu, menu, secondPage, signIn, signOut, signedInAsAdmin, rowOfStarted, startedJob, roomForJobs, RUN_JOBS, patiently, openPart } from './support'

test.describe.configure({ mode: 'serial' })

const SECOND = { username: 'e2e-second', password: '', chosen: 'a quite different phrase of their own' }
let runPath = ''

test('an admin creates a user, who must change the password at first sign-in', async ({ page, browser }) => {
  await signedInAsAdmin(page)
  await menu(page).getByRole('link', { name: 'Users' }).click()
  const form = page.getByRole('form', { name: 'Create a user' })
  await form.getByLabel('Username').fill(SECOND.username)
  await form.getByRole('button', { name: 'Create the user' }).click()
  await page.getByRole('alertdialog').getByRole('button').first().click()
  SECOND.password = (await page.locator('code').textContent()) ?? ''
  expect(SECOND.password).not.toBe('')

  const second = await secondPage(browser)
  await signIn(second, SECOND)
  await expect(second).toHaveURL(/\/change-password$/)
  await second.getByLabel('Current password').fill(SECOND.password)
  await second.getByLabel('New password', { exact: true }).fill(SECOND.chosen)
  await second.getByLabel('New password again').fill(SECOND.chosen)
  await second.getByRole('button', { name: /change/i }).click()
  await expect(second).not.toHaveURL(/\/change-password$/)
  await expect(second.getByRole('navigation', { name: 'Pages' })).toBeVisible()
  await second.context().close()
})

test('the admin enters a risk-free rate and the reminder goes', async ({ page }) => {
  noRateIsEntered()
  await signedInAsAdmin(page)
  await expect(page.getByText(/^Enter the repo rate/)).toBeVisible()
  await page.getByRole('link', { name: 'Open the repo rate' }).click()
  await expect(menu(page).getByRole('link', { name: 'Repo rate' })).toHaveAttribute('aria-current', 'page')
  const form = page.getByRole('form', { name: 'Enter a rate' })
  const today = new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata' }).format(new Date())
  await form.getByLabel(/from/i).fill(today)
  await form.getByLabel(/rate/i).first().fill('5.50')
  await form.getByRole('button', { name: 'Enter the rate' }).click()
  await page.getByRole('alertdialog').getByRole('button').first().click()
  await expect(page.getByRole('cell', { name: '5.50' }).first()).toBeVisible()
  await page.reload()
  await expect(page.getByRole('heading', { name: 'The RBI repo rate' })).toBeVisible()
  await expect(page.getByText("Check RBI's repo rate")).toHaveCount(0)
  await expect(page.getByText('Enter the repo rate')).toHaveCount(0)
})

test('build, run and read every tab of the result', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, 'the pages straddle')
  runPath = new URL(page.url()).pathname

  await expect(page.getByRole('region', { name: 'The result' })).toContainText(/brokerage/)
  await expect(page.getByRole('group', { name: 'Net profit' })).toContainText(/Over [1-9]\d* trades? in \d+ trading days/)

  await page.getByRole('tab', { name: 'Trades' }).click()
  const trades = page.getByRole('region', { name: 'Trades' })
  await expect(trades.getByRole('cell', { name: 'Exit time', exact: true }).first()).toBeVisible()
  await trades.getByRole('button', { name: /show its legs$/ }).first().click()
  await expect(trades.getByRole('table', { name: /^Legs of the trade entered/ })).toBeVisible()
  await expect(trades.getByText(/^All \d+ trades? of this view/)).toBeVisible()
  await trades.getByRole('button', { name: 'Filter' }).click()
  await trades.getByRole('group', { name: 'DTE' }).getByLabel('0', { exact: true }).check()
  await expect(trades.getByRole('group', { name: 'Filters set' })).toContainText('DTE 0')
  await expect(trades.getByText(/^The filter keeps \d+ trades?/)).toBeVisible()

  await openPart(page, 'Days')
  await expect(page.getByRole('cell', { name: '2026-10-19' }).first()).toBeVisible()
  await openPart(page, 'Events')
  await expect(page.getByRole('region', { name: 'Events' }).getByRole('row').nth(1)).toBeVisible()
  await page.getByRole('tab', { name: 'All figures' }).click()
  await expect(page.getByRole('region', { name: 'Analyses' })).toBeVisible()
  await page.getByRole('searchbox', { name: 'Find a figure' }).fill('sharpe above zero')
  await expect(page.getByRole('row', { name: /^Chance that the true Sharpe ratio is above zero/ })).toBeVisible()
  for (const [tab, section] of [
    ['When it works', 'Split the trades by'],
    ['Risk and confidence', 'How far it fell'],
    ['Costs and margin', 'What trading cost'],
  ]) {
    await page.getByRole('tab', { name: tab }).click()
    await expect(page.getByRole('region', { name: section })).toBeVisible()
  }

  await menu(page).getByRole('link', { name: 'Runs', exact: true }).click()
  await expect(page.getByRole('link', { name: /the pages straddle/ }).first()).toBeVisible()
  await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
  await page.getByRole('link', { name: 'the pages straddle' }).first().click()
  await expect(page.getByRole('heading', { name: 'the pages straddle' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Edit as version 2' })).toBeVisible()
})

test('share the run with a second user, who reads it and can change nothing', async ({ page, browser }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await page.goto(runPath)
  await page.getByRole('button', { name: 'Share' }).click()
  const share = page.getByRole('region', { name: 'Share' })
  await share.getByRole('checkbox', { name: SECOND.username, exact: true }).check()
  await share.getByRole('button', { name: 'Share read-only' }).click()
  await expect(share.getByRole('list', { name: 'Shared with' })).toContainText(SECOND.username)

  const second = await secondPage(browser)
  await signIn(second, { username: SECOND.username, password: SECOND.chosen })
  await menu(second).getByRole('link', { name: 'Shared with me' }).click()
  await second
    .getByRole('link', { name: /the pages straddle/ })
    .first()
    .click()
  await expect(second.getByText(new RegExp(ADMIN.username)).first()).toBeVisible()
  await expect(second.getByRole('group', { name: 'Net profit' })).toBeVisible()
  await expect(second.getByRole('button', { name: 'Apply' })).toHaveCount(0)
  await expect(second.getByRole('button', { name: 'Share' })).toHaveCount(0)
  await signOut(second, SECOND.username)
  await expect(second).toHaveURL(/\/login$/)
  await second.context().close()
})

test('a user who is not the admin chooses a brokerage plan for a run (ACC-6)', async ({ page, browser }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  const entered = await patiently(async () => page.request.post('/api/v1/admin/brokerage-plans', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: {
      name: 'the flat plan',
      instrument_kind: 'index_option',
      per_order_paise: 2000,
      pct: null,
      cap_paise: null,
      effective_from: '2026-01-01',
      note: null,
    },
  }))
  expect(entered.status()).toBe(201)
  await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
  await page.getByRole('link', { name: 'the pages straddle' }).first().click()
  await page.getByRole('tab', { name: 'Sharing' }).click()
  const give = page.getByRole('group', { name: 'Give a copy' })
  await give.getByRole('checkbox', { name: SECOND.username, exact: true }).check()
  await give.getByRole('button', { name: 'Give a copy' }).click()
  await expect(give.getByRole('list', { name: 'What was sent' })).toContainText('has a copy of version 1')

  const second = await secondPage(browser)
  await signIn(second, { username: SECOND.username, password: SECOND.chosen })
  await menu(second).getByRole('link', { name: 'Strategies', exact: true }).click()
  await second
    .getByRole('link', { name: /^Set up a run of/ })
    .first()
    .click()
  await expect(second.getByRole('option', { name: /the flat plan/ })).toBeAttached()
  await second
    .getByRole('combobox', { name: 'Brokerage plan' })
    .selectOption({ label: 'the flat plan, index_option, from 2026-01-01' })
  await roomForJobs(second, RUN_JOBS)
  const started = startedJob(second, 'runs')
  await second.getByRole('button', { name: 'Start' }).click()
  await expect(second).toHaveURL(/\/jobs$/)
  const run = await rowOfStarted(second, started)
  await expect(run).toContainText('done', { timeout: 45_000 })
  await run.getByRole('link').first().click()
  await expect(second.getByRole('group', { name: 'Net profit' })).not.toContainText('Brokerage is not in it')
  await second.context().close()
})

test('with the hold on and the session open, Start says the run waits and no strategy can be attached', async ({
  page,
}) => {
  const closes = Date.now() + 3_600_000
  await page.route('**/api/v1/market/status', (route) =>
    route.fulfill({
      json: {
        trading_day: true,
        session_open: true,
        opens_ts: Date.now() - 3_600_000,
        closes_ts: closes,
        hold_on: true,
        work_held: true,
        held_jobs: 0,
        queued_work_starts_ts: closes,
        holidays_entered: true,
      },
    }),
  )
  await signedInAsAdmin(page)
  await expect(page.getByText(/Backtesting resumes at the close/)).toBeVisible()
  await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
  await page
    .getByRole('link', { name: /Set up a run of/ })
    .first()
    .click()
  await expect(page.getByText(/The market is open: the run starts after the close/)).toBeVisible()
  await fromTheMenu(page, 'Replay')
  await expect(page.getByRole('combobox', { name: 'Strategy', exact: true })).toBeDisabled()
  await expect(page.getByRole('form', { name: 'Open a day' })).toContainText(/can be attached again at the close/)
})

test('replay: a day opens, plays at 60x, and the clock changes at most three times a second', async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await page.goto('/replay?date=2026-10-28&underlying=NIFTY')
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toBeVisible()
  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '60x' }).click()
  await page.evaluate(() => {
    const node = document.querySelector('[aria-label="Replay clock"]')
    const stamps: number[] = []
    new MutationObserver(() => stamps.push(performance.now())).observe(node as Node, {
      characterData: true,
      childList: true,
      subtree: true,
    })
    Object.assign(window, { clockChanges: stamps })
  })
  await page.getByRole('button', { name: 'Play' }).click()
  await page.waitForTimeout(6_000)
  const stamps = await page.evaluate(() => (window as unknown as { clockChanges: number[] }).clockChanges)
  expect(stamps.length).toBeGreaterThan(5)
  const busiest = Math.max(...stamps.map((from) => stamps.filter((at) => at >= from && at < from + 1_000).length))
  expect(busiest).toBeLessThanOrEqual(3)
})
