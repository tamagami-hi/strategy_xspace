import { type Page, expect, test } from '@playwright/test'
import { signedInAsAdmin } from './support'

const ADMIN_MENU = [
  ['People', ['Users', 'Usage', 'Audit']],
  ['Market data', ['Registry and archive', 'Store', 'Holidays', 'Events']],
  ['Costs and rates', ['Lot sizes', 'Charges', 'Sessions', 'Brokerage plans', 'Repo rate']],
  ['System', ['All jobs', 'Settings', 'Service health']],
] as const

const FORMER_PAGES = [
  ['/admin/users', 'People', 'Users'],
  ['/admin/usage', 'People', 'Usage'],
  ['/admin/audit', 'People', 'Audit'],
  ['/admin/market', 'Market data', 'Registry and archive'],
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

test('the Admin menu group reaches every admin page through its four pages and their tabs', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  const menu = page.getByRole('navigation', { name: 'Pages' }).getByRole('group', { name: 'Admin' })
  await expect(menu.getByRole('link')).toHaveText(ADMIN_MENU.map(([item]) => item))
  for (const [item, tabs] of ADMIN_MENU) {
    await menu.getByRole('link', { name: item }).click()
    await expect(page.getByRole('heading', { level: 1, name: item })).toBeVisible()
    await expect(menu.getByRole('link', { name: item })).toHaveAttribute('aria-current', 'page')
    const list = page.getByRole('tablist', { name: item })
    await expect(list.getByRole('tab')).toHaveText([...tabs])
    for (const tab of tabs) {
      await list.getByRole('tab', { name: tab }).click()
      await expect(list.getByRole('tab', { name: tab })).toHaveAttribute('aria-selected', 'true')
      await expect(page.getByRole('tabpanel', { name: tab })).toBeVisible()
      await nothingRefused(page)
    }
  }
  await page.reload()
  await expect(page.getByRole('tablist', { name: 'System' }).getByRole('tab', { name: 'Service health' })).toHaveAttribute(
    'aria-selected',
    'true',
  )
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
