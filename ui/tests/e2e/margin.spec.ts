import { expect, test } from '@playwright/test'
import { buildAndRun, cellsOf, shownAnalysis, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const BEFORE = '2026-10-26'
const LABEL = 'exchange margin, latest published parameters, no broker add-ons'
const PARTS = ['SPAN', 'Exposure (ELM)', 'Premium payable']
const SPAN_PAISE = '₹7,800.00'
const ELM = '₹65,000.00'
const PEAK = '₹72,800.00'

test("a run's margin is worked out by itself and reads its peak, its label and its parts", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the margined straddle', { from: DAY, to: DAY, capital: '50000' })
  const { analysis, numbers, id } = await shownAnalysis(page, 'margin', 'Margin')
  const [, peak, basis, , method] = await cellsOf(numbers, 'Peak margin')
  expect([peak, basis]).toEqual([PEAK, '1'])
  expect(method).toContain(`reached on ${DAY}`)
  expect(method).toContain(LABEL)
  expect((await cellsOf(numbers, 'Days of margin above the capital'))[1]).toBe('1 day')
  expect((await cellsOf(numbers, 'Days of unknown margin'))[1]).toBe('0 days')
  const bar = analysis.getByRole('img', { name: 'Margin, day by day' })
  for (const part of PARTS) {
    await expect(bar).toContainText(part)
  }
  await expect(analysis.getByText(/^Exchange margin, latest published parameters.*Not in it: delivery margin/)).toBeVisible()

  await page.goto(`/analyses/${id}`)
  const tables = page.getByRole('region', { name: 'Tables' })
  await tables.getByRole('button', { name: 'Margin, each held day' }).click()
  const days = tables.getByRole('table', { name: 'Margin, each held day' })
  expect((await cellsOf(days, DAY)).slice(1, 5)).toEqual([SPAN_PAISE, ELM, '₹0.00', PEAK])
  await tables.getByRole('button', { name: 'The files read' }).click()
  const files = tables.getByRole('table', { name: 'The files read' })
  await expect(files.getByRole('cell', { name: 'nsccl.20261028.i1', exact: true })).toBeVisible()
  await expect(files.getByRole('cell', { name: 'F_AEL_OPT_CONTRACTS_28102026.csv.gz', exact: true })).toBeVisible()
})

test('a held day with no file leaves the worked out figures unknown, says why once and keeps the known day', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the half margined range', { from: BEFORE, to: DAY })
  const { analysis, numbers, id } = await shownAnalysis(page, 'margin', 'Margin')
  expect((await cellsOf(numbers, 'Peak margin'))[1]).toBe("needs every held day's margin")
  expect((await cellsOf(numbers, 'Days of unknown margin'))[1]).toBe('1 day')
  await expect(analysis.getByText(/with no SPAN file in force/)).toHaveCount(1)

  await page.goto(`/analyses/${id}`)
  const tables = page.getByRole('region', { name: 'Tables' })
  await tables.getByRole('button', { name: 'Margin, each held day' }).click()
  const days = tables.getByRole('table', { name: 'Margin, each held day' })
  expect((await cellsOf(days, DAY))[4]).toBe(PEAK)
  const unread = await cellsOf(days, BEFORE)
  expect(unread[4]).toBe('unknown')
  expect(unread.at(-1)).toBe('unknown: no SPAN file was in force for NIFTY')
})
