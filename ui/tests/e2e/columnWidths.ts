import { type Locator, type Page, expect } from '@playwright/test'
import { READ_FRESH_MS } from '../../src/api/queryClient'
import type { Made } from './steadyMade'
import { type TradesPart, openPart } from './support'

export type Item = Record<string, unknown>

export interface WidthView {
  name: string
  table: string
  served: RegExp
  field?: string
  base: (items: Item[]) => Item
  row: (base: Item, at: number, again: boolean) => Item
  open: (page: Page, made: Made) => Promise<unknown>
  refetch: 'focus' | 'poll'
  newestFirst: boolean
  figures?: readonly string[]
}

interface Reading {
  heads: number[]
  cols: number
  layout: string
  cut: string[]
  cutFigures: string[]
  named: string[]
  drawn: number[]
}

export const WINDOW = { width: 1280, height: 800 }
export const WIDTH_TEST_MS = 180_000
export const ROWS = 500
const WIDEST = [250, 499]
export const LONG = 'a value longer than any other in its column, so an automatic layout would widen it, '.repeat(2)
export const SEVEN_FIGURE_PAISE = -12_34_567_89
const SCALE = 1_000_000
const WITHIN_REM = 0.01
const FRESH_MARGIN_MS = 1_000
const POSITIONS = ['top', 'half', 'end'] as const
const THEMES = ['dark', 'light'] as const
const TABLE_ROWS = 'tbody tr[aria-rowindex]'
const LEG_ROWS = 'tbody tr'
const SEVEN_FIGURES = '-₹12,34,567.89'

export function widest(at: number, again: boolean) {
  return WIDEST.includes(at) || (again && at === 0)
}

export function scaled(metrics: unknown) {
  if (metrics === null || typeof metrics !== 'object') {
    return metrics
  }
  const entries = Object.entries(metrics as Item).map(([key, metric]) => {
    const value = (metric as { value?: unknown } | null)?.value
    return typeof value === 'number' ? [key, { ...(metric as Item), value: value * SCALE }] : [key, metric]
  })
  return { ...Object.fromEntries(entries), labels: [LONG] }
}

export async function tab(page: Page, path: string, name: string) {
  await page.goto(path)
  await page.getByRole('tab', { name, exact: true }).click()
}

export async function part(page: Page, path: string, name: TradesPart) {
  await page.goto(path)
  await openPart(page, name)
}

async function servedWide(page: Page, view: WidthView) {
  const calls = { count: 0 }
  const field = view.field ?? 'items'
  await page.route(view.served, async (route) => {
    const answer = await route.fetch()
    const body = (await answer.json()) as Record<string, unknown>
    const again = calls.count > 0
    calls.count += 1
    const base = view.base(body[field] as Item[])
    const rows = Array.from({ length: ROWS }, (_, at) => view.row(base, view.newestFirst ? ROWS - 1 - at : at, again))
    await route.fulfill({ response: answer, json: { ...body, [field]: rows, next_cursor: null, total: ROWS } })
  })
  return calls
}

function read(table: Locator, figures: readonly string[], rowsAre = TABLE_ROWS): Promise<Reading> {
  return table.evaluate((element, [named, listed]) => {
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    const heads = [...element.querySelectorAll<HTMLElement>('thead th')]
    const cut = (cell: HTMLElement) => cell.scrollWidth > cell.clientWidth
    const columns = heads.flatMap((head, at) => (named.includes(head.textContent ?? '') ? [at] : []))
    const rows = [...element.querySelectorAll<HTMLElement>(listed)]
    return {
      heads: heads.map((head) => head.getBoundingClientRect().width / rem),
      cols: element.querySelectorAll('colgroup > col').length,
      layout: getComputedStyle(element).tableLayout,
      cut: heads.filter(cut).map((head) => head.textContent ?? ''),
      cutFigures: rows.flatMap((row) =>
        columns.filter((at) => cut(row.children[at] as HTMLElement)).map((at) => `${heads[at].textContent}: ${row.children[at].textContent}`),
      ),
      named: columns.map((at) => heads[at].textContent ?? ''),
      drawn: rows.map((row) => Number(row.getAttribute('aria-rowindex')) - 2),
    }
  }, [figures, rowsAre] as const)
}

async function scrolledTo(table: Locator, where: (typeof POSITIONS)[number]) {
  await table.evaluate(async (element, [place, rows, middle]) => {
    const box = element.parentElement as HTMLElement
    const settled = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
    const drawn = () => [...element.querySelectorAll('tbody tr[aria-rowindex]')].map((row) => Number(row.getAttribute('aria-rowindex')) - 2)
    const atEnd = () => box.scrollTop + box.clientHeight >= box.scrollHeight - 1
    if (place === 'top') {
      box.scrollTop = 0
      await settled()
      return
    }
    if (place === 'end') {
      for (let tries = 0; tries < 40 && !(atEnd() && drawn().includes(rows - 1)); tries += 1) {
        box.scrollTop = box.scrollHeight
        await settled()
      }
      return
    }
    let [low, high] = [0, box.scrollHeight]
    for (let tries = 0; tries < 40 && !drawn().includes(middle); tries += 1) {
      box.scrollTop = (low + high) / 2
      await settled()
      if (Math.max(...drawn()) < middle) {
        low = box.scrollTop
      } else {
        high = box.scrollTop
      }
    }
  }, [where, ROWS, WIDEST[0]] as const)
}

async function refetched(page: Page, view: WidthView, calls: { count: number }) {
  if (view.refetch === 'poll') {
    await expect.poll(() => calls.count, { message: `${view.name} is polled` }).toBeGreaterThan(1)
    return
  }
  const before = calls.count
  await page.waitForTimeout(READ_FRESH_MS + FRESH_MARGIN_MS)
  await page.evaluate(() => window.dispatchEvent(new Event('visibilitychange')))
  await expect.poll(() => calls.count, { message: `${view.name} is read again` }).toBeGreaterThan(before)
}

function moves(readings: Reading[]) {
  return readings[0].heads.map((_, column) => {
    const widths = readings.flatMap((reading) => (column < reading.heads.length ? [reading.heads[column]] : []))
    return Math.max(...widths) - Math.min(...widths)
  })
}

async function readEverywhere(page: Page, view: WidthView, table: Locator, calls: { count: number }) {
  const figures = view.figures ?? []
  const readings: Reading[] = []
  for (const where of POSITIONS) {
    await scrolledTo(table, where)
    readings.push(await read(table, figures))
  }
  expect(readings[1].drawn, `${view.name}: the middle's widest row is drawn halfway`).toContain(WIDEST[0])
  expect(readings[2].drawn, `${view.name}: the last, widest row is drawn at the end`).toContain(WIDEST[1])
  await refetched(page, view, calls)
  await expect(table).toHaveAttribute('aria-rowcount', String(ROWS + 1))
  readings.push(await read(table, figures))
  await scrolledTo(table, 'top')
  readings.push(await read(table, figures))
  return [...readings, ...(await readInEachTheme(page, table, figures))]
}

async function readInEachTheme(page: Page, table: Locator, figures: readonly string[], rowsAre = TABLE_ROWS) {
  const readings: Reading[] = []
  for (const theme of THEMES) {
    await page.evaluate((each) => {
      document.documentElement.dataset.theme = each
    }, theme)
    readings.push(await read(table, figures, rowsAre))
  }
  return readings
}

function expectStill(name: string, readings: Reading[], figures: readonly string[]) {
  const moved = moves(readings)
  const counts = [...new Set(readings.map((reading) => reading.heads.length))].join(' and ')
  console.log(`columns ${name}: ${counts} columns, largest move ${Math.max(...moved).toFixed(3)} rem`)
  expect.soft(readings.map((reading) => reading.heads.length), `${name}: the same columns at every reading`).toEqual(readings.map(() => readings[0].heads.length))
  expect.soft(Math.max(...moved), `${name}: no column moves`).toBeLessThanOrEqual(WITHIN_REM)
  for (const reading of readings) {
    expect.soft(reading.named.toSorted(), `${name}: every figure checked has its column`).toEqual(figures.toSorted())
    expect.soft(reading.cols, `${name}: one col per column`).toBe(reading.heads.length)
    expect.soft(reading.layout, `${name}: a fixed layout`).toBe('fixed')
    expect.soft(reading.cut, `${name}: no header cut short`).toEqual([])
    expect.soft(reading.cutFigures, `${name}: no figure cut short`).toEqual([])
  }
}

export async function heldSteady(page: Page, made: Made, view: WidthView) {
  const calls = await servedWide(page, view)
  await view.open(page, made)
  const table = page.getByRole('table', { name: view.table })
  await expect(table).toHaveAttribute('aria-rowcount', String(ROWS + 1))
  expectStill(view.name, await readEverywhere(page, view, table, calls), view.figures ?? [])
  await page.unrouteAll({ behavior: 'ignoreErrors' })
}

export async function legsHeldSteady(page: Page, made: Made, view: WidthView, figures: readonly string[]) {
  const calls = await servedWide(page, view)
  await view.open(page, made)
  await page.getByRole('table', { name: view.table }).getByRole('button', { name: /show its legs$/ }).first().click()
  const legs = page.getByRole('table', { name: /^Legs of the trade entered/ })
  await expect(legs).toHaveCount(1)
  await expect(legs).not.toContainText(SEVEN_FIGURES)
  const narrow = await read(legs, figures, LEG_ROWS)
  await refetched(page, view, calls)
  await expect(legs).toContainText(SEVEN_FIGURES)
  const wide = await read(legs, figures, LEG_ROWS)
  expectStill(`${view.name}, the legs`, [narrow, wide, ...(await readInEachTheme(page, legs, figures, LEG_ROWS))], figures)
  await page.unrouteAll({ behavior: 'ignoreErrors' })
}
