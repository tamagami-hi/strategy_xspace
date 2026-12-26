import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Page, expect, test } from '@playwright/test'
import { menu, signedInAsAdmin } from './support'

const PHONE = { width: 375, height: 812 }
const LOW = { width: 1280, height: 480 }
const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/menu/shots', import.meta.url))

const GROUPS: Record<string, readonly (readonly [string, RegExp, string])[]> = {
  Dashboard: [['Home', /\/$/, 'Home']],
  Build: [
    ['Strategies', /\/strategies$/, 'Strategies'],
    ['New strategy', /\/strategies\/new$/, 'New strategy'],
  ],
  Explore: [
    ['Replay', /\/replay$/, ''],
    ['Simulator', /\/simulator$/, 'Simulator'],
    ['What if', /\/what-if$/, 'What if'],
  ],
  Test: [
    ['New run', /\/runs\/new(\?strategy=)?$/, 'New run'],
    ['Runs', /\/runs$/, 'Runs'],
    ['New sweep', /\/sweeps\/new(\?strategy=)?$/, 'New sweep'],
    ['Sweeps', /\/sweeps$/, 'Sweeps'],
    ['Analyses', /\/analyses$/, 'Analyses'],
    ['Compare', /\/compare$/, 'Compare'],
  ],
  Activity: [
    ['Jobs', /\/jobs$/, 'Jobs'],
    ['Shared with me', /\/shared$/, 'Shared with me'],
    ['Share', /\/share$/, 'Share'],
  ],
  People: [
    ['Users', /\/admin\/users$/, 'Users'],
    ['Usage', /\/admin\/usage$/, 'Usage'],
    ['Audit', /\/admin\/audit$/, 'Audit'],
  ],
  'Market data': [
    ['Archive and scans', /\/admin\/market$/, 'Archive and scans'],
    ['Lots by day', /\/admin\/lot-days$/, 'Lots by day'],
    ['Store', /\/admin\/storage$/, 'Store'],
    ['Holidays', /\/admin\/holidays$/, 'Holidays'],
    ['Special sessions', /\/admin\/special-sessions$/, 'Special sessions'],
    ['Events', /\/admin\/events$/, 'Events'],
  ],
  'Costs and rates': [
    ['Lot sizes', /\/admin\/costs$/, 'Lot sizes'],
    ['Splits, bonuses and rights', /\/admin\/costs\/splits$/, 'Splits, bonuses and rights'],
    ['Charges', /\/admin\/costs\/charges$/, 'Charges'],
    ['Sessions', /\/admin\/costs\/sessions$/, 'Sessions'],
    ['Brokerage plans', /\/admin\/costs\/plans$/, 'Brokerage plans'],
    ['Freeze quantities', /\/admin\/costs\/freezes$/, 'Freeze quantities'],
    ['Repo rate', /\/admin\/rates$/, 'Repo rate'],
  ],
  System: [
    ['All jobs', /\/admin\/jobs$/, 'All jobs'],
    ['Settings', /\/admin\/settings$/, 'Settings'],
    ['Claude connections', /\/admin\/claude$/, 'Claude connections'],
    ['Service health', /\/admin\/health$/, 'Service health'],
  ],
  Help: [['Docs', /\/docs$/, 'Docs']],
  Account: [['Change password', /\/change-password$/, '']],
}

async function fitsThePhone(page: Page, where: string) {
  await page.waitForLoadState('networkidle')
  expect(await page.evaluate(() => document.documentElement.scrollWidth), where).toBeLessThanOrEqual(PHONE.width)
}

for (const [group, items] of Object.entries(GROUPS)) {
  test(`the ${group} group of the menu reaches each of its pages and marks it`, async ({ page }) => {
    await signedInAsAdmin(page)
    const listed = menu(page).getByRole('group', { name: group })
    await expect(listed.getByRole('link')).toHaveText(items.map(([name]) => name))
    for (const [name, path, title] of items) {
      await listed.getByRole('link', { name, exact: true }).click()
      await expect(page).toHaveURL(path)
      await expect(listed.getByRole('link', { name, exact: true })).toHaveAttribute('aria-current', 'page')
      await expect(menu(page).locator('[aria-current="page"]')).toHaveCount(1)
      if (title !== '') {
        await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
      }
      await expect(page.getByRole('alert')).toHaveCount(0)
    }
  })
}

test('the quick New buttons at the top of the menu open each setup', async ({ page }) => {
  await signedInAsAdmin(page)
  const quick = page.getByRole('group', { name: 'New' })
  for (const [name, path] of [
    ['Strategy', /\/strategies\/new$/],
    ['Run', /\/runs\/new(\?strategy=)?$/],
    ['Sweep', /\/sweeps\/new(\?strategy=)?$/],
  ] as const) {
    await quick.getByRole('link', { name, exact: true }).click()
    await expect(page).toHaveURL(path)
  }
})

test('a group folds, stays folded after a reload, and unfolds', async ({ page }) => {
  await signedInAsAdmin(page)
  const toggle = menu(page).getByRole('button', { name: 'Costs and rates' })
  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-expanded', 'false')
  await expect(menu(page).getByRole('link', { name: 'Brokerage plans' })).toHaveCount(0)
  await page.reload()
  await expect(menu(page).getByRole('button', { name: 'Costs and rates' })).toHaveAttribute('aria-expanded', 'false')
  await menu(page).getByRole('button', { name: 'Costs and rates' }).click()
  await expect(menu(page).getByRole('link', { name: 'Brokerage plans' })).toBeVisible()
})

for (const theme of ['dark', 'light'] as const) {
  test(`in the ${theme} theme Explore stands below Build, and a low window scrolls the menu to its last entry`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.setViewportSize({ width: 1280, height: 800 })
    await signedInAsAdmin(page)
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
    const tops = await menu(page)
      .getByRole('button', { name: /^(Build|Explore|Test)$/ })
      .evaluateAll((buttons) => buttons.map((button) => [button.textContent, button.getBoundingClientRect().top] as const))
    expect(tops.toSorted((one, other) => one[1] - other[1]).map(([name]) => name)).toEqual(['Build', 'Explore', 'Test'])
    await expect(menu(page).getByRole('link', { name: 'Simulator' })).toBeInViewport({ ratio: 1 })
    mkdirSync(SHOTS, { recursive: true })
    await page.screenshot({ path: `${SHOTS}/${theme}.png` })
    await page.setViewportSize(LOW)
    const last = menu(page).getByRole('button', { name: 'Sign out' })
    await expect(last).not.toBeInViewport()
    await menu(page).getByRole('link', { name: 'Home' }).hover()
    await page.mouse.wheel(0, 5_000)
    await expect(last).toBeInViewport({ ratio: 1 })
    await page.screenshot({ path: `${SHOTS}/${theme}-low.png` })
  })
}

test('the menu folds to its icons and keeps every page reachable', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.getByRole('button', { name: 'Collapse the menu' }).click()
  const nav = menu(page)
  await nav.getByRole('link', { name: 'Jobs', exact: true }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  await nav.getByRole('link', { name: 'Brokerage plans', exact: true }).click()
  await expect(page).toHaveURL(/\/admin\/costs\/plans$/)
  await page.reload()
  await expect(page.getByRole('button', { name: 'Expand the menu' })).toBeVisible()
  await page.getByRole('button', { name: 'Expand the menu' }).click()
})

test('at 375 px the menu is a drawer that reaches a page, and the jobs and run lists keep to the screen', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.setViewportSize(PHONE)
  await expect(menu(page)).toBeHidden()
  await page.getByRole('button', { name: 'Open the menu' }).click()
  const drawer = page.getByRole('dialog', { name: 'Menu' })
  await expect(drawer).toBeInViewport()
  await drawer.getByRole('link', { name: 'Jobs', exact: true }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  await expect(drawer).toHaveCount(0)
  await fitsThePhone(page, '/jobs')
  for (const path of ['/', '/runs', '/sweeps', '/shared', '/compare']) {
    await page.goto(path)
    await fitsThePhone(page, path)
  }
})
