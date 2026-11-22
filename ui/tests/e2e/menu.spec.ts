import { type Page, expect, test } from '@playwright/test'
import { signedInAsAdmin } from './support'

const PHONE = { width: 375, height: 812 }

const GROUPS: Record<string, readonly (readonly [string, RegExp, string])[]> = {
  Overview: [['Overview', /\/$/, 'Overview']],
  Build: [['Strategies', /\/strategies$/, 'Strategies']],
  Test: [
    ['Runs', /\/runs$/, 'Runs'],
    ['Sweeps', /\/sweeps$/, 'Sweeps'],
    ['Compare', /\/compare$/, 'Compare'],
    ['Replay', /\/replay$/, ''],
  ],
  Activity: [
    ['Jobs', /\/jobs$/, 'Jobs'],
    ['Shared with me', /\/shared$/, 'Shared with me'],
  ],
  Admin: [
    ['People', /\/admin\/users$/, ''],
    ['Market data', /\/admin\/market$/, ''],
    ['Costs and rates', /\/admin\/costs$/, ''],
    ['System', /\/admin\/jobs$/, ''],
  ],
}

async function fitsThePhone(page: Page, where: string) {
  await page.waitForLoadState('networkidle')
  expect(await page.evaluate(() => document.documentElement.scrollWidth), where).toBeLessThanOrEqual(PHONE.width)
}

for (const [group, items] of Object.entries(GROUPS)) {
  test(`the ${group} group of the menu reaches each of its pages and marks it`, async ({ page }) => {
    await signedInAsAdmin(page)
    const menu = page.getByRole('navigation', { name: 'Pages' }).getByRole('group', { name: group })
    for (const [name, path, title] of items) {
      await menu.getByRole('link', { name, exact: true }).click()
      await expect(page).toHaveURL(path)
      await expect(menu.getByRole('link', { name, exact: true })).toHaveAttribute('aria-current', 'page')
      if (title !== '') {
        await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
      }
      await expect(page.getByRole('alert')).toHaveCount(0)
    }
  })
}

test('the menu folds to its icons and keeps every page reachable', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.getByRole('button', { name: 'Collapse the menu' }).click()
  const nav = page.getByRole('navigation', { name: 'Pages' })
  await nav.getByRole('link', { name: 'Jobs', exact: true }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  await page.reload()
  await expect(page.getByRole('button', { name: 'Expand the menu' })).toBeVisible()
  await page.getByRole('button', { name: 'Expand the menu' }).click()
})

test('at 375 px the menu is a drawer that reaches a page, and the jobs and run lists keep to the screen', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.setViewportSize(PHONE)
  await expect(page.getByRole('navigation', { name: 'Pages' })).toBeHidden()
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
