import { type Page, expect } from '@playwright/test'

export const VIEWPORT = { width: 1280, height: 800 }
export const DAY = '2026-10-26'
export const SETTLED_WITHIN_MS = 10_000
export const THREE_PM = 15 * 60
const READ_EVERY_MS = 100
const TIME_AXIS = 'tr:last-child > td:nth-child(2)'
export const PRICE_AXIS = 'tr:first-child > td:nth-child(3)'
const CLOCK_LABEL = /^(\d{2}):(\d{2})(?::\d{2})?$/

interface Painted {
  at: number
  texts: string[]
}

declare global {
  interface Window {
    __painted: WeakMap<HTMLCanvasElement, Painted>
  }
}

const OFF_THE_CHARTS = { x: 2, y: 2 }

export async function menuClosed(page: Page) {
  await page.keyboard.press('Escape')
  await page.mouse.move(OFF_THE_CHARTS.x, OFF_THE_CHARTS.y)
}

export function chart(page: Page, at: number) {
  return page.getByRole('region', { name: `Chart ${at}`, exact: true })
}

export async function seekTo(page: Page, seconds: number) {
  const slider = page.getByRole('slider', { name: 'Seek' })
  const first = Number(await slider.getAttribute('min'))
  await slider.fill(String(first + seconds * 1000))
  await slider.press('Shift')
}

export function watchPaintedTexts(page: Page) {
  return page.addInitScript(() => {
    const painted = new WeakMap<HTMLCanvasElement, Painted>()
    Object.defineProperty(window, '__painted', { value: painted })
    const fill = CanvasRenderingContext2D.prototype.fillText
    CanvasRenderingContext2D.prototype.fillText = function (text: string, x: number, y: number, most?: number) {
      const at = Number(document.timeline.currentTime)
      const before = painted.get(this.canvas)
      painted.set(this.canvas, { at, texts: before?.at === at ? [...before.texts, text] : [text] })
      fill.call(this, text, x, y, most)
    }
  })
}

export function paintedOn(page: Page, at: number, cell: string) {
  return chart(page, at)
    .locator(`.tv-lightweight-charts table ${cell} canvas`)
    .evaluateAll((all) => all.flatMap((each) => window.__painted.get(each as HTMLCanvasElement)?.texts ?? []).toSorted())
}

export async function latestTimeLabel(page: Page, at: number) {
  const minutes = (await paintedOn(page, at, TIME_AXIS)).flatMap((label) => {
    const found = CLOCK_LABEL.exec(label)
    return found ? [Number(found[1]) * 60 + Number(found[2])] : []
  })
  return Math.max(-1, ...minutes)
}

export async function framedToThree(page: Page, at: number, when: string) {
  await expect
    .poll(() => latestTimeLabel(page, at), { message: `chart ${at} is framed to 15:00 or later ${when}`, timeout: SETTLED_WITHIN_MS })
    .toBeGreaterThanOrEqual(THREE_PM)
}

export async function fitted(page: Page, at: number) {
  const fit = chart(page, at).getByRole('button', { name: 'Fit' })
  if ((await fit.getAttribute('aria-pressed')) !== 'true') {
    await fit.click()
  }
  await expect(fit).toHaveAttribute('aria-pressed', 'true')
}

export async function showing(page: Page, layout: string, count: number) {
  await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: layout }).click()
  await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(count)
  await page.mouse.move(0, 0)
}

export async function settledPrices(page: Page, at: number) {
  let last = await paintedOn(page, at, PRICE_AXIS)
  await expect
    .poll(
      async () => {
        const next = await paintedOn(page, at, PRICE_AXIS)
        const same = next.join(' ') === last.join(' ')
        last = next
        return same && next.length > 0
      },
      { message: 'the price axis stops changing', timeout: SETTLED_WITHIN_MS, intervals: [READ_EVERY_MS] },
    )
    .toBe(true)
  return last
}

export async function dragThePriceAxis(page: Page, at: number) {
  const axis = await chart(page, at).locator(`.tv-lightweight-charts table ${PRICE_AXIS}`).boundingBox()
  if (axis === null) {
    throw new Error('the price axis is not on the page')
  }
  await page.mouse.move(axis.x + axis.width / 2, axis.y + axis.height * 0.4)
  await page.mouse.down()
  await page.mouse.move(axis.x + axis.width / 2, axis.y + axis.height * 0.7, { steps: 8 })
  await page.mouse.up()
  await page.mouse.move(0, 0)
}
