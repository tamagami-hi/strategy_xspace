import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, cellsOf, csrfOf, shownAnalysis, signedInAsAdmin, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const BEFORE = '2026-10-26'
const LABEL = 'exchange margin, latest published parameters, no broker add-ons'
const PARTS = ['SPAN', 'Exposure (ELM)', 'Premium payable']
const SPAN_PAISE = '₹7,800.00'
const ELM = '₹65,000.00'
const PEAK = '₹72,800.00'
const WORKED_WITHIN_MS = 90_000
const STORED = `SPAN files are stored from ${DAY} to ${DAY}`

function marginUsed(page: Page) {
  return page.getByRole('region', { name: 'Margin used' })
}

async function tileText(page: Page, name: string) {
  await page.getByRole('tab', { name: 'Costs and margin' }).click()
  const tile = marginUsed(page).getByRole('group', { name, exact: true })
  await expect(tile).toBeVisible({ timeout: WORKED_WITHIN_MS })
  return (await tile.textContent()) ?? ''
}

test("a run's margin is worked out by itself and reads its peak, its label and its parts", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the margined straddle', { from: DAY, to: DAY, capital: '50000' })
  await page.getByRole('tab', { name: 'Costs and margin' }).click()
  await expect(marginUsed(page)).toContainText(LABEL)
  expect(await tileText(page, 'Peak margin used')).toContain(`${PEAK}reached on ${DAY} at`)
  expect(await tileText(page, 'Share of the capital entered')).toContain('146%')
  expect(await tileText(page, 'Days above the capital entered')).toContain('1 day')
  expect(await tileText(page, 'Gain on capital')).toMatch(/^Gain on capital-?\d+(\.\d+)?%the net P&L/)
  expect(await tileText(page, 'Gain on peak margin')).toMatch(/^Gain on peak margin-?\d+(\.\d+)?%/)
  await expect(marginUsed(page).getByText(/^Margin unknown/)).toHaveCount(0)
  const { analysis, numbers, id } = await shownAnalysis(page, 'margin', 'Margin')
  const [, peak, basis, , method] = await cellsOf(numbers, 'Most margin blocked')
  expect([peak, basis]).toEqual([PEAK, '1'])
  expect(method).toContain(`reached on ${DAY}`)
  expect(method).toContain(LABEL)
  expect((await cellsOf(numbers, 'Days with more margin than capital'))[1]).toBe('1 day')
  expect((await cellsOf(numbers, 'Days with margin unknown'))[1]).toBe('0 days')
  const bar = analysis.getByRole('img', { name: 'Margin blocked, day by day' })
  for (const part of PARTS) {
    await expect(bar).toContainText(part)
  }
  await expect(analysis.getByText(/^What the exchange would have blocked for the trades held/)).toBeVisible()
  await expect(analysis.getByText(/^Exchange margin, latest published parameters.*Not in it: delivery margin/)).toBeVisible()

  await page.goto(`/analyses/${id}`)
  const tables = page.getByRole('region', { name: 'Tables' })
  await tables.getByRole('button', { name: 'Margin blocked, each held day' }).click()
  const days = tables.getByRole('table', { name: 'Margin blocked, each held day' })
  expect((await cellsOf(days, DAY)).slice(1, 5)).toEqual([SPAN_PAISE, ELM, '₹0.00', PEAK])
  await tables.getByRole('button', { name: 'The files read' }).click()
  const files = tables.getByRole('table', { name: 'The files read' })
  await expect(files.getByRole('cell', { name: 'nsccl.20261028.i1', exact: true })).toBeVisible()
  await expect(files.getByRole('cell', { name: 'F_AEL_OPT_CONTRACTS_28102026.csv.gz', exact: true })).toBeVisible()
})

test('a held day with no file leaves the figures over every day unknown, says why once, and gives those over the known day', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the half margined range', { from: BEFORE, to: DAY })
  expect(await tileText(page, 'Peak margin used')).toContain("needs every held day's margin")
  expect(await tileText(page, 'Share of the capital entered')).toContain('needs')
  expect(await tileText(page, 'Gain on capital')).toContain('needs capital')
  await expect(marginUsed(page).getByText(`Margin unknown on 1 day of 2 held days: 1 with no SPAN file in force; ${STORED}. A figure that needs those days stays unknown.`)).toBeVisible()
  await expect(marginUsed(page).getByLabel('Margin beside the capital')).not.toContainText('₹')
  const known = await tileText(page, 'Peak margin, known days')
  expect(known).toContain(PEAK)
  expect(known).toContain(`over 1 of 2 held days, leaving out ${BEFORE}`)
  const gain = await tileText(page, "Gain on the known days' peak margin")
  expect(gain).toContain(`the view's whole net P&L over the peak margin of 1 of 2 held days, leaving out ${BEFORE}`)
  const { analysis, numbers, id } = await shownAnalysis(page, 'margin', 'Margin')
  expect((await cellsOf(numbers, 'Most margin blocked'))[1]).toBe("needs every held day's margin")
  expect((await cellsOf(numbers, 'Most margin blocked, known days only'))[1]).toBe(PEAK)
  expect((await cellsOf(numbers, 'Days with margin unknown'))[1]).toBe('1 day')
  await expect(analysis.getByText(/with no SPAN file in force/)).toHaveCount(1)

  await page.goto(`/analyses/${id}`)
  const tables = page.getByRole('region', { name: 'Tables' })
  await tables.getByRole('button', { name: 'Margin blocked, each held day' }).click()
  const days = tables.getByRole('table', { name: 'Margin blocked, each held day' })
  expect((await cellsOf(days, DAY))[4]).toBe(PEAK)
  const unread = await cellsOf(days, BEFORE)
  expect(unread[4]).toBe('unknown')
  expect(unread.at(-1)).toBe('unknown: no SPAN file was in force for NIFTY')
})

test('a view whose margin was removed offers to work it out, and shows it once it is worked out', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the margin asked for again', { from: DAY, to: DAY, capital: '100000' })
  await tileText(page, 'Peak margin used')
  const { id } = await shownAnalysis(page, 'margin', 'Margin')
  const removed = await patiently(async () => page.request.delete(`/api/v1/analyses/${id}`, { headers: { 'X-SSP-CSRF': await csrfOf(page) } }))
  expect(removed.status()).toBe(204)
  await page.reload()
  await page.getByRole('tab', { name: 'Costs and margin' }).click()
  await expect(marginUsed(page).getByText('No margin has been worked out for this view.')).toBeVisible()
  await marginUsed(page).getByRole('button', { name: 'Work out the margin' }).click()
  expect(await tileText(page, 'Peak margin used')).toContain(PEAK)
  expect(await tileText(page, 'Share of the capital entered')).toContain('72.8%')
  expect(await tileText(page, 'Days above the capital entered')).toContain('0 days')
})
