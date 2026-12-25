import { type Page, expect, test } from '@playwright/test'
import { fromTheMenu, closeTheSessionToday, signedInAsAdmin as signIn, tile, rowOfStarted, startedJob, roomForJobs, RUN_JOBS, ONE_JOB, patiently } from './support'

async function runsMade(page: Page) {
  const listed = (await (await patiently(() => page.request.get('/api/v1/runs?limit=500'))).json()) as { items: unknown[] }
  return listed.items.length
}

async function overHowMany(page: Page) {
  return (await page.getByRole('group', { name: 'Net profit' }).getByText(/^Over \d+ trades? in /).textContent()) ?? ''
}

test('sign in, build the straddle, run it, read its trades, and adjust it with no new run', async ({ page }) => {
  test.setTimeout(120_000)
  await signIn(page)
  await closeTheSessionToday(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await expect(page.getByRole('radio', { name: 'INDIAVIX' })).toBeDisabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the e2e straddle')
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await page.getByRole('button', { name: 'Validate' }).click()
  await expect(page.getByText('The document is valid.')).toBeVisible()
  await page.getByRole('button', { name: 'Save as version 1' }).click()

  await expect(page.getByRole('heading', { name: 'Run the e2e straddle, version 1' })).toBeVisible()
  await expect(page.getByLabel('From', { exact: true })).toHaveValue('2026-10-19')
  await expect(page.getByLabel('To', { exact: true })).toHaveValue('2026-10-28')
  await roomForJobs(page, RUN_JOBS)
  const started = startedJob(page, 'runs')
  await page.getByRole('button', { name: 'Start' }).click()

  await expect(page).toHaveURL(/\/jobs$/)
  const newest = await rowOfStarted(page, started)
  await expect(newest).toContainText('done', { timeout: 60_000 })
  const runs = await runsMade(page)
  await newest.getByRole('link').first().click()

  await expect(page.getByText("The base view: the strategy's own filters and slippage percentage")).toBeVisible()
  await expect(page.getByRole('group', { name: 'Net profit' })).toContainText('Brokerage is not in it')
  const baseNet = await tile(page, 'Net profit')
  const baseTrades = await overHowMany(page)
  await page.getByRole('tab', { name: 'Trades' }).click()
  const trades = page.getByRole('region', { name: 'Trades' })
  await expect(trades.getByRole('row')).not.toHaveCount(1)
  await expect(trades.getByRole('cell', { name: 'Exit time', exact: true }).first()).toBeVisible()
  await page.getByRole('tab', { name: 'Summary' }).click()

  await page.getByRole('button', { name: 'Adjust' }).click()
  const adjust = page.getByRole('dialog', { name: 'Adjust the result' })
  await adjust.getByLabel('Slippage %', { exact: true }).fill('1.5')
  await adjust.getByLabel('VIX rule').selectOption('above')
  await adjust.getByLabel('India VIX').fill('15')
  await roomForJobs(page, ONE_JOB)
  await adjust.getByRole('button', { name: 'Apply' }).click()
  await expect(page.getByText('An adjustment: slippage 1.5%; VIX above 15.00; every DTE; every weekday')).toBeVisible()
  await expect(adjust).toHaveCount(0)
  await expect(page.getByText(/Recorded one more trial of the strategy's family: \d+ trials/)).toBeVisible()
  await expect.poll(() => tile(page, 'Net profit')).not.toBe(baseNet)
  expect(await overHowMany(page)).not.toBe(baseTrades)

  await fromTheMenu(page, 'Jobs')
  await expect(page.getByRole('row', { name: /^Analysis / }).first()).toBeVisible()
  expect(await runsMade(page)).toBe(runs)
})
