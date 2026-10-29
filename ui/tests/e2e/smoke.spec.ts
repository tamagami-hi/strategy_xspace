import { expect, test } from '@playwright/test'

test('ssp-app serves the dashboard, which reads a healthy service and database', async ({
  page,
  request,
}) => {
  const health = await request.get('/health')
  expect(health.ok()).toBe(true)
  expect(await health.json()).toMatchObject({ status: 'ok', db: 'ok' })
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'StrategySpace' })).toBeVisible()
  await expect(page.getByText('Service: ok')).toBeVisible()
  await expect(page.getByText('Database: ok')).toBeVisible()
})
