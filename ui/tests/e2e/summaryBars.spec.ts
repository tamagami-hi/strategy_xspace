import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const SIZES = [
  { width: 1280, height: 800 },
  { width: 390, height: 844 },
]
const CARDS = ['Profit by month', 'Profit by week']
const ONE_PIXEL = 1

async function offTheZeroLine(page: Page, card: string) {
  return page.getByRole('region', { name: card }).evaluate((node) => {
    const line = [...node.querySelectorAll('[data-zero]')].at(-1)?.getBoundingClientRect().bottom ?? Number.NaN
    const bars = [...node.querySelectorAll<HTMLElement>('button [data-tone]')]
    return bars.map((bar) => {
      const { top, bottom } = bar.getBoundingClientRect()
      return Math.abs((bar.dataset.tone === 'loss' ? top : bottom) - line)
    })
  })
}

test('the bars of the months and the weeks stand on the line of ₹0, on a desk and on a phone', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, 'the straddle whose bars stand', { slippage: '' })
  await page.getByRole('tab', { name: 'Summary' }).click()
  for (const size of SIZES) {
    await page.setViewportSize(size)
    for (const card of CARDS) {
      const off = await offTheZeroLine(page, card)
      expect(off.length, `${card} at ${size.width}`).toBeGreaterThan(0)
      expect(Math.max(...off), `${card} at ${size.width}`).toBeLessThanOrEqual(ONE_PIXEL)
    }
  }
})
