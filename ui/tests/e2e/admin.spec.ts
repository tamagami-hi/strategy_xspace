import { type Page, expect, test } from '@playwright/test'
import { menu, signedInAsAdmin } from './support'

const ADMIN_MENU = [
  ['People', ['Users', 'Usage', 'Audit']],
  ['Market data', ['Archive and scans', 'Lots by day', 'Store', 'Holidays', 'Special sessions', 'Events']],
  ['Costs and rates', ['Lot sizes', 'Splits, bonuses and rights', 'Charges', 'Sessions', 'Brokerage plans', 'Freeze quantities', 'Repo rate']],
  ['System', ['All jobs', 'Settings', 'Claude connections', 'Service health']],
] as const

const FORMER_PAGES = [
  ['/admin/users', 'People', 'Users'],
  ['/admin/usage', 'People', 'Usage'],
  ['/admin/audit', 'People', 'Audit'],
  ['/admin/market', 'Market data', 'Archive and scans'],
  ['/admin/storage', 'Market data', 'Store'],
  ['/admin/holidays', 'Market data', 'Holidays'],
  ['/admin/events', 'Market data', 'Events'],
  ['/admin/costs', 'Costs and rates', 'Lot sizes'],
  ['/admin/rates', 'Costs and rates', 'Repo rate'],
  ['/admin/jobs', 'System', 'All jobs'],
  ['/admin/settings', 'System', 'Settings'],
] as const

async function nothingRefused(page: Page) {
  await page.waitForLoadState('networkidle')
  await expect(page.getByRole('alert')).toHaveCount(0)
}

test('the Admin menu group reaches every admin page as its own entry, its tabs still a second way in', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  const admin = menu(page).getByRole('group', { name: 'Admin' })
  await expect(admin.getByRole('link')).toHaveText(ADMIN_MENU.flatMap(([, pages]) => [...pages]))
  for (const [group, pages] of ADMIN_MENU) {
    const listed = admin.getByRole('group', { name: group })
    for (const name of pages) {
      await listed.getByRole('link', { name, exact: true }).click()
      await expect(page.getByRole('heading', { level: 1, name })).toBeVisible()
      await expect(listed.getByRole('link', { name, exact: true })).toHaveAttribute('aria-current', 'page')
      await expect(page.getByRole('navigation', { name: 'Breadcrumb' }).getByRole('link', { name: group })).toBeVisible()
      const list = page.getByRole('tablist', { name: group })
      await expect(list.getByRole('tab')).toHaveText([...pages])
      await expect(list.getByRole('tab', { name })).toHaveAttribute('aria-selected', 'true')
      await expect(page.getByRole('tabpanel', { name })).toBeVisible()
      await nothingRefused(page)
    }
  }
  await menu(page).getByRole('link', { name: 'Lot sizes' }).click()
  const tabs = page.getByRole('tablist', { name: 'Costs and rates' })
  await tabs.getByRole('tab', { name: 'Brokerage plans' }).click()
  await expect(page).toHaveURL(/\/admin\/costs\/plans$/)
  await expect(menu(page).getByRole('link', { name: 'Brokerage plans' })).toHaveAttribute('aria-current', 'page')
  await page.reload()
  await expect(page.getByRole('tablist', { name: 'Costs and rates' }).getByRole('tab', { name: 'Brokerage plans' })).toHaveAttribute(
    'aria-selected',
    'true',
  )
  await menu(page).getByRole('link', { name: 'Service health' }).click()
  await expect(page.getByText('Service: ok')).toBeVisible()
})

test('every former admin path still opens, as its tab on its page, with nothing refused', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  for (const [path, group, tab] of FORMER_PAGES) {
    await page.goto(path)
    const chosen = page.getByRole('tablist', { name: group }).getByRole('tab', { name: tab })
    await expect(chosen, path).toHaveAttribute('aria-selected', 'true')
    await nothingRefused(page)
  }
})
