import { expect, test } from '@playwright/test'
test('ssp-app serves the dashboard, which reads a healthy service and database once signed in', async ({
  page,
  request,
}) => {
  const health = await request.get('/health')
  expect(health.ok()).toBe(true)
  expect(await health.json()).toMatchObject({ status: 'ok', db: 'ok' })
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'StrategySpace' })).toBeVisible()
  await expect(page).toHaveURL(/\/login$/)
  await expect(page.getByText('Signed in to Google as e2e@strategyspace.test')).toBeVisible()
  await page.getByLabel('Username').fill('e2e-admin')
  await page.getByLabel('Password').fill('the end-to-end admin password')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.getByRole('navigation', { name: 'Pages' }).getByRole('link', { name: 'All jobs' }).click()
  await page.getByRole('tab', { name: 'Service health' }).click()
  const shown = page.getByRole('region', { name: 'Service health' })
  await expect(shown.getByText('Service: ok')).toBeVisible()
  await expect(shown.getByText('Database: ok')).toBeVisible()
})
