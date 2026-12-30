import { type Locator, type Page, expect } from '@playwright/test'

export const THEMES = ['dark', 'light'] as const
export const SIZES = [
  { width: 1280, height: 720 },
  { width: 1366, height: 768 },
  { width: 2000, height: 1125 },
] as const

export async function wears(page: Page, theme: (typeof THEMES)[number]) {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
}

export async function tooNarrowBy(box: Locator): Promise<number> {
  await box.page().evaluate(() => document.fonts.ready)
  return box.evaluate((held) => {
    const select = held as HTMLSelectElement
    const bare = select.cloneNode(false) as HTMLSelectElement
    bare.append(...[...select.selectedOptions].map((each) => each.cloneNode(true)))
    bare.style.width = 'auto'
    bare.style.position = 'absolute'
    select.after(bare)
    const needs = bare.getBoundingClientRect().width
    bare.remove()
    return needs - select.getBoundingClientRect().width
  })
}

export async function faultsOf(page: Page): Promise<string[]> {
  await page.evaluate(() => document.fonts.ready)
  return page.evaluate(() => {
    const ROOM = 1.5
    const main = document.querySelector('section[aria-label="What if"]') as HTMLElement
    const faults: string[] = []
    const say = (each: Element) => `${each.tagName.toLowerCase()} "${(each.getAttribute('aria-label') ?? each.textContent ?? '').trim().slice(0, 60)}"`
    const isSeen = (each: Element) => {
      const { width, height } = each.getBoundingClientRect()
      return width > 1 && height > 1 && getComputedStyle(each).visibility !== 'hidden'
    }
    if (document.documentElement.scrollWidth > window.innerWidth) {
      faults.push('the page scrolls sideways')
    }
    if (document.documentElement.scrollHeight > window.innerHeight + ROOM) {
      faults.push(`the page scrolls down by ${document.documentElement.scrollHeight - window.innerHeight}`)
    }
    const between = main.querySelector('[role="separator"]')
    const [big, column] = [between?.previousElementSibling, between?.nextElementSibling].map((side) => side?.getBoundingClientRect())
    if (big !== undefined && column !== undefined && (Math.abs(big.width - column.width) > ROOM || Math.abs(big.height - column.height) > ROOM)) {
      faults.push(`the two sides are not equal: ${big.width} by ${big.height} and ${column.width} by ${column.height}`)
    }
    for (const each of main.querySelectorAll('[role="tablist"], [role="tabpanel"], [role="tabpanel"] *')) {
      if (['auto', 'scroll'].includes(getComputedStyle(each).overflowX) && each.scrollWidth > each.clientWidth + ROOM) {
        faults.push(`scrolls sideways by ${each.scrollWidth - each.clientWidth}: ${say(each)}`)
      }
    }
    for (const each of main.querySelectorAll<HTMLElement>('p, button, h2, h3, td, th, label, legend, dd, dt, li')) {
      const hides = getComputedStyle(each).overflow !== 'visible'
      if (isSeen(each) && each.scrollWidth > each.clientWidth + ROOM && getComputedStyle(each).display !== 'inline' && !(hides && each.title !== '')) {
        faults.push(`cut off: ${say(each)}`)
      }
      for (let around = each.parentElement; around !== null && around !== main; around = around.parentElement) {
        const { overflowY } = getComputedStyle(around)
        const isHidden = overflowY === 'hidden' || overflowY === 'clip'
        if (isHidden && isSeen(each) && each.getBoundingClientRect().bottom > around.getBoundingClientRect().bottom + ROOM) {
          faults.push(`cut off below: ${say(each)}`)
          break
        }
        if (overflowY === 'auto' || overflowY === 'scroll') {
          break
        }
      }
      const line = each.closest('[data-line]')
      if (line !== null && isSeen(each) && each.getBoundingClientRect().bottom > line.getBoundingClientRect().bottom + ROOM) {
        faults.push(`below its line: ${say(each)}`)
      }
    }
    const pieces = [...main.querySelectorAll('button, select, input, p, h3, [role="timer"]')].filter(
      (each) => isSeen(each) && each.closest('[role="tabpanel"], [data-place], details, [role="alert"]') === null,
    )
    pieces.forEach((one, at) => {
      const box = one.getBoundingClientRect()
      for (const other of pieces.slice(at + 1)) {
        const next = other.getBoundingClientRect()
        const wide = Math.min(box.right, next.right) - Math.max(box.left, next.left)
        const high = Math.min(box.bottom, next.bottom) - Math.max(box.top, next.top)
        if (!one.contains(other) && !other.contains(one) && wide > ROOM && high > ROOM) {
          faults.push(`over each other: ${say(one)} and ${say(other)}`)
        }
      }
    })
    return faults
  })
}
