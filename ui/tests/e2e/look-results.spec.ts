import { type Browser, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import {
  ADMIN,
  buildAndRun,
  closeTheSessionToday,
  declareParameter,
  fromTheMenu,
  menu,
  openPart,
  TRADES_PARTS,
  roomForJobs,
  secondPage,
  signIn,
  signedInAsAdmin,
  rowOfStarted,
  startedJob,
} from './support'

test.describe.configure({ mode: 'serial' })

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/results/shots/', import.meta.url))
const WIDE = { width: 1280, height: 800 }
const THEMES = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const
const OWNER = { username: 'e2e-look-owner', password: '', chosen: 'the look owner picks this phrase' }
const RUN_TABS = ['Summary', 'Trades', 'When it works', 'Risk and confidence', 'Costs and margin', 'All figures']
const SWEEP_TABS = ['Summary', 'Is it real', 'Heatmap', 'Analysis']
const RUN_JOBS = 10
const SETTLE_MS = 600

type Theme = keyof typeof THEMES

const made = { run: '', shared: '', sweep: '' }

async function ownerWithAPassword(page: Page, browser: Browser) {
  await menu(page).getByRole('link', { name: 'Users' }).click()
  const form = page.getByRole('form', { name: 'Create a user' })
  await form.getByLabel('Username').fill(OWNER.username)
  await form.getByRole('button', { name: 'Create the user' }).click()
  await page.getByRole('alertdialog').getByRole('button').first().click()
  OWNER.password = (await page.locator('code').textContent()) ?? ''
  const owner = await secondPage(browser)
  await signIn(owner, OWNER)
  await owner.getByLabel('Current password').fill(OWNER.password)
  await owner.getByLabel('New password', { exact: true }).fill(OWNER.chosen)
  await owner.getByLabel('New password again').fill(OWNER.chosen)
  await owner.getByRole('button', { name: /change/i }).click()
  await expect(owner).not.toHaveURL(/\/change-password$/)
  await expect(owner.getByRole('navigation', { name: 'Pages' })).toBeVisible()
  return owner
}

async function sharedWithTheAdmin(owner: Page) {
  await buildAndRun(owner, 'the shared look straddle')
  made.shared = new URL(owner.url()).pathname
  await owner.getByRole('button', { name: 'Share' }).click()
  const share = owner.getByRole('region', { name: 'Share' })
  await share.getByRole('checkbox', { name: ADMIN.username, exact: true }).check()
  await share.getByRole('button', { name: 'Share read-only' }).click()
  await expect(share.getByRole('list', { name: 'Shared with' })).toContainText(ADMIN.username)
}

async function sweptByTheAdmin(page: Page) {
  await fromTheMenu(page, 'New strategy')
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the swept look straddle')
  await declareParameter(page, 1, 'sl_pct', '25', '20 30')
  const leg = page.getByRole('group', { name: 'Leg 1' })
  await leg.getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await leg.getByRole('combobox', { name: 'Stop-loss value: set to' }).selectOption('sl_pct')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await page.getByRole('link', { name: 'Sweep this version instead' }).click()
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await roomForJobs(page, RUN_JOBS)
  const started = startedJob(page, 'sweeps')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const sweep = await rowOfStarted(page, started)
  await expect(sweep).toContainText('done', { timeout: 90_000 })
  await sweep.getByRole('link').first().click()
  await expect(page.getByRole('region', { name: 'Sweep result' })).toBeVisible()
  made.sweep = new URL(page.url()).pathname
}

async function looksRight(page: Page, theme: Theme, shot: string) {
  await page.waitForLoadState('networkidle')
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(SETTLE_MS)
  await expect(page.locator('html'), shot).toHaveAttribute('data-theme', theme)
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), shot).toBe(THEMES[theme])
  const main = page.locator('main')
  await expect(main, shot).toBeVisible()
  const text = (await main.innerText()).trim()
  expect(text.length, `${shot} has an empty main`).toBeGreaterThan(0)
  expect(text, shot).not.toMatch(/something went wrong|not found/i)
  expect(await page.evaluate(() => document.documentElement.scrollWidth), `${shot} scrolls sideways`).toBeLessThanOrEqual(
    WIDE.width,
  )
  await page.screenshot({ path: `${SHOTS}${shot}-${theme}.png`, fullPage: true })
}

async function everyTab(page: Page, theme: Theme, page_: string, tabs: string[]) {
  for (const tab of tabs) {
    await page.getByRole('tab', { name: tab, exact: true }).click()
    await expect(page.getByRole('tab', { name: tab, exact: true })).toHaveAttribute('aria-selected', 'true')
    await looksRight(page, theme, `${page_}-${tab.toLowerCase().replaceAll(' ', '-')}`)
  }
}

test('the runs, the shared run and the sweep the look shows are made', async ({ page, browser }) => {
  test.setTimeout(360_000)
  mkdirSync(SHOTS, { recursive: true })
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await roomForJobs(page, RUN_JOBS)
  const owner = await ownerWithAPassword(page, browser)
  await sharedWithTheAdmin(owner)
  await owner.context().close()
  await buildAndRun(page, 'the look straddle')
  made.run = new URL(page.url()).pathname
  await sweptByTheAdmin(page)
})

for (const theme of Object.keys(THEMES) as Theme[]) {
  test(`every results page keeps UI-2's ${theme} theme at 1280 wide`, async ({ page }) => {
    test.setTimeout(240_000)
    await page.setViewportSize(WIDE)
    await signedInAsAdmin(page)
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)

    await page.goto('/runs')
    await expect(page.getByRole('link', { name: 'the look straddle' }).first()).toBeVisible()
    await looksRight(page, theme, 'runs')

    await page.goto(made.run)
    await expect(page.getByText("The base view: the strategy's own filters and slippage percentage")).toBeVisible()
    await expect(page.getByText(/^Read only:/)).toHaveCount(0)
    await everyTab(page, theme, 'run', RUN_TABS)
    for (const part of TRADES_PARTS) {
      await openPart(page, part)
      await looksRight(page, theme, `run-trades-${part.toLowerCase().replaceAll(' ', '-')}`)
    }

    await page.goto('/shared')
    await expect(page.getByRole('link', { name: 'the shared look straddle' }).first()).toBeVisible()
    await looksRight(page, theme, 'shared')
    await page.goto(made.shared)
    await expect(page.getByText(`Read only: shared by ${OWNER.username}`)).toBeVisible()
    await looksRight(page, theme, 'run-shared')

    await page.goto('/sweeps')
    await expect(page.getByRole('link').filter({ hasText: 'the swept look straddle' }).first()).toBeVisible()
    await looksRight(page, theme, 'sweeps')
    await page.goto(made.sweep)
    await expect(page.getByRole('region', { name: 'Sweep result' })).toBeVisible()
    await everyTab(page, theme, 'sweep', SWEEP_TABS)

    const runs = [made.run, made.shared].map((path) => path.split('/').at(-1)).join(',')
    await page.goto(`/compare?runs=${runs}`)
    await expect(page.getByRole('table', { name: 'Headline metrics' })).toBeVisible()
    await looksRight(page, theme, 'compare')

    await page.goto('/analyses')
    const analyses = page.getByRole('table', { name: 'Analyses' })
    await expect(analyses.getByRole('row').filter({ hasText: 'the look straddle' }).first()).toBeVisible()
    await looksRight(page, theme, 'analyses')
    await analyses.getByRole('row').filter({ hasText: 'the look straddle' }).first().getByRole('link').first().click()
    await expect(page.getByRole('heading', { level: 1, name: /^Analysis/ })).toBeVisible()
    await looksRight(page, theme, 'analysis')
  })
}
