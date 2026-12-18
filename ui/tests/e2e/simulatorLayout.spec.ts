import { type Locator, type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const NEAR_THE_BOTTOM_REM = 2
const SIZES = [
  { width: 1280, height: 800, besideEachOther: false, moreRowsThan: 4 },
  { width: 1920, height: 1080, besideEachOther: true, moreRowsThan: 12 },
] as const
const CHAIN_SHARE = 0.65
const CHAIN_LEAST_REM = 60.5
const EDGE_SLACK = 1
const SPLITS = [
  { width: 1920, height: 1080, chain: 'its share' },
  { width: 1760, height: 1000, chain: 'its least width' },
] as const

async function openTheDay(page: Page, size: { width: number; height: number }) {
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.setViewportSize(size)
  await page.goto(`/simulator?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Open the day' }).click()
  await expect(page.getByRole('table', { name: 'Option chain' }).locator('tbody tr').first()).toBeVisible()
}

async function rootFont(page: Page) {
  return page.evaluate(() => Number.parseFloat(getComputedStyle(document.documentElement).fontSize))
}

async function roomUnder(panel: Locator) {
  return panel.evaluate((box) => window.innerHeight - box.getBoundingClientRect().bottom)
}

async function box(locator: Locator) {
  const found = await locator.boundingBox()
  if (!found) {
    throw new Error('a panel has no box')
  }
  return found
}

for (const size of SIZES) {
  test(`the chain fits its panel with no sideways scroll, and the panels reach the window's bottom, at ${size.width} by ${size.height}`, async ({ page }) => {
    test.setTimeout(120_000)
    await openTheDay(page, size)
    const scroller = page.getByRole('table', { name: 'Option chain' }).locator('xpath=..')
    await expect.poll(() => scroller.evaluate((box) => box.scrollWidth - box.clientWidth)).toBe(0)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(size.width)
    const most = NEAR_THE_BOTTOM_REM * (await rootFont(page))
    const panels = size.besideEachOther ? ['Chain and positions', 'Payoff and analysis'] : ['Chain and positions']
    for (const name of panels) {
      const room = await roomUnder(page.getByRole('region', { name }))
      expect(room, `${name}: the room under it`).toBeGreaterThanOrEqual(0)
      expect(room, `${name}: the room under it`).toBeLessThanOrEqual(most)
    }
    const rows = await scroller.evaluate((box) => box.clientHeight / (box.querySelector('tbody tr')?.getBoundingClientRect().height ?? 1))
    expect(rows).toBeGreaterThan(size.moreRowsThan)
  })
}

for (const size of SPLITS) {
  test(`beside the analysis the chain takes ${size.chain}, 65% of the two panels or at least 60.5rem, with no room left over, at ${size.width} by ${size.height}`, async ({ page }) => {
    test.setTimeout(120_000)
    await openTheDay(page, size)
    const chainPanel = page.getByRole('region', { name: 'Chain and positions' })
    const sides = await box(chainPanel.locator('xpath=..'))
    const chain = await box(chainPanel)
    const analysis = await box(page.getByRole('region', { name: 'Payoff and analysis' }))
    expect(analysis.y, 'the analysis beside the chain').toBe(chain.y)
    expect(Math.abs(chain.x - sides.x), 'the chain at the left edge').toBeLessThanOrEqual(EDGE_SLACK)
    expect(Math.abs(analysis.x + analysis.width - (sides.x + sides.width)), 'the analysis to the right edge').toBeLessThanOrEqual(EDGE_SLACK)
    const share = chain.width / (chain.width + analysis.width)
    const least = CHAIN_LEAST_REM * (await rootFont(page))
    if (size.chain === 'its share') {
      expect(share, `the chain's share: ${chain.width} of ${chain.width + analysis.width}`).toBeCloseTo(CHAIN_SHARE, 2)
    } else {
      expect(share, 'the chain more than its share').toBeGreaterThan(CHAIN_SHARE)
      expect(Math.abs(chain.width - least), `the chain ${chain.width} wide, its least ${least}`).toBeLessThanOrEqual(EDGE_SLACK)
    }
    const scroller = page.getByRole('table', { name: 'Option chain' }).locator('xpath=..')
    await expect.poll(() => scroller.evaluate((table) => table.scrollWidth - table.clientWidth)).toBe(0)
  })
}

const ANALYSIS_TABS = ['Payoff', 'Legs', 'Greeks', 'Charts', 'Alerts', 'Activity'] as const
const HEIGHT_SLACK = 1

test('the analysis panel keeps one height on every tab, and a long Legs tab scrolls inside it, at 1920 by 1080', async ({ page }) => {
  test.setTimeout(120_000)
  await openTheDay(page, { width: 1920, height: 1080 })
  const chain = page.getByRole('table', { name: 'Option chain' })
  for (const near of ['tr[data-atm="true"]', 'tr[data-atm="true"] + tr', 'tr[data-atm="true"] + tr + tr']) {
    const row = chain.locator(`tbody ${near}`)
    await row.getByRole('button', { name: /^Sell .* CE$/ }).click()
    await row.getByRole('button', { name: /^Sell .* PE$/ }).click()
  }
  const analysis = page.getByRole('region', { name: 'Payoff and analysis' })
  await page.getByRole('tab', { name: 'Legs' }).click()
  for (const id of [1, 2, 3, 4, 5, 6]) {
    await page.getByRole('button', { name: `Settings of leg ${id}` }).click()
  }
  const legs = analysis.getByRole('tabpanel')
  await expect.poll(() => legs.evaluate((panel) => panel.scrollHeight - panel.clientHeight)).toBeGreaterThan(0)
  const heights: number[] = []
  for (const name of ANALYSIS_TABS) {
    await analysis.getByRole('tab', { name }).click()
    heights.push((await box(analysis)).height)
  }
  const chainHeight = (await box(page.getByRole('region', { name: 'Chain and positions' }))).height
  for (const [at, height] of heights.entries()) {
    expect(Math.abs(height - chainHeight), `${ANALYSIS_TABS[at]}: ${height} beside the chain's ${chainHeight}`).toBeLessThanOrEqual(HEIGHT_SLACK)
  }
})
