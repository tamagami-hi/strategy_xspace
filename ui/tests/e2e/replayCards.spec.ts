import { type Locator, type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, savedStraddle, signedInAsAdmin } from './support'

const DAY = '2026-10-28'
const VIEWPORTS = [
  { width: 1280, height: 800 },
  { width: 1600, height: 900 },
]
const HUNDREDTHS = 100
const NOTHING_HELD = 'nothing is held yet'
const BOTH_LEGS_HELD = '₹72,800.00'
const PARTS = 'SPAN ₹7,800.00 · exposure ₹65,000.00 · premium ₹0.00'
const ENDED_WITHIN_MS = 60_000
const CARDS = ['Positions and P&L', "The strategy's events"]

function heightInRem(card: Locator) {
  return card.evaluate((node, hundredths) => {
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    return Math.round((node.getBoundingClientRect().height / rem) * hundredths) / hundredths
  }, HUNDREDTHS)
}

async function heights(page: Page) {
  return Promise.all(CARDS.map((name) => heightInRem(page.getByRole('region', { name }))))
}

function scrollsInside(card: Locator) {
  return card.evaluate((node) => {
    const body = node.lastElementChild
    return body === null ? 'none' : getComputedStyle(body).overflowY
  })
}

for (const viewport of VIEWPORTS) {
  test(`at ${viewport.width} by ${viewport.height} the panel's two cards share one height and Positions and P&L shows the margin in use`, async ({
    page,
  }) => {
    test.setTimeout(150_000)
    await page.setViewportSize(viewport)
    await signedInAsAdmin(page)
    await closeTheSessionToday(page)
    const strategy = `the carded straddle at ${viewport.width}`
    await savedStraddle(page, strategy)
    await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
    await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${strategy} (NIFTY)` })
    await page.getByRole('button', { name: 'Watch the day' }).click()
    await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText('09:15:00')
    const positions = page.getByRole('region', { name: CARDS[0] })
    const margin = positions.getByRole('group', { name: 'Margin in use' })
    await expect(margin).toContainText(NOTHING_HELD)

    const [first, second] = await heights(page)
    expect(first, 'the cards stand one above the other in the panel').toBeGreaterThan(10)
    expect(second, 'the two cards share one height before any position').toBe(first)
    for (const name of CARDS) {
      expect(await scrollsInside(page.getByRole('region', { name })), `${name} scrolls inside itself`).toBe('auto')
    }

    await page.getByRole('button', { name: 'On five minutes' }).click()
    await page.getByRole('button', { name: 'On five minutes' }).click()
    await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText('09:25:00')
    await expect(positions.getByRole('list', { name: 'Open positions' }).getByRole('listitem')).toHaveCount(2)
    await expect(margin).toContainText(BOTH_LEGS_HELD)
    await expect(margin).toContainText(PARTS)
    await expect(margin.getByText(/^Margin unknown/)).toHaveCount(0)
    expect(await heights(page), 'the two cards keep one height with positions open').toEqual([first, first])

    const slider = page.getByRole('slider', { name: 'Seek' })
    await slider.focus()
    await page.keyboard.press('End')
    await expect(page.getByRole('status', { name: 'End of the day' })).toBeVisible({ timeout: ENDED_WITHIN_MS })
    await expect(positions.getByRole('list', { name: 'Closed positions' }).getByRole('listitem').first()).toBeVisible()
    expect(await heights(page), 'the two cards keep one height at the end of the day').toEqual([first, first])
  })
}
