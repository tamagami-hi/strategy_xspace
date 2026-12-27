import { type APIResponse, type Page, expect, test } from '@playwright/test'
import type { Catalogue, UnderlyingEntry } from '../../src/api/types'
import { fromTheMenu, signedInAsAdmin, patiently } from './support'

const BEONEDGE_UNDERLYINGS = 230
const STEP_OF_VIEW = 0.4
const STEADY_WITHIN = 1.5
const FILLED_WITHIN_MS = 30_000
const SCROLLED_WITHIN_MS = 120_000

interface Shown {
  scrollTop: number
  scrollHeight: number
  clientHeight: number
  viewTop: number
  viewBottom: number
  rows: { name: string; top: number; bottom: number }[]
}

function widened(real: Catalogue): Catalogue {
  const clones = Array.from({ length: BEONEDGE_UNDERLYINGS - real.underlyings.length }, (_, index): UnderlyingEntry => {
    const base = real.underlyings[index % real.underlyings.length]
    return {
      ...base,
      name: `${base.name}${String(index).padStart(3, '0')}`,
      instruments: base.instruments.slice(0, 1 + (index % base.instruments.length)),
    }
  })
  return { ...real, underlyings: [...real.underlyings, ...clones] }
}

async function shown(page: Page): Promise<Shown> {
  await page.evaluate(
    () => new Promise((settled) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(settled)))),
  )
  return page.getByRole('table', { name: 'What can be backtested' }).evaluate((table) => {
    const scroller = table.parentElement as HTMLElement
    const box = scroller.getBoundingClientRect()
    const viewTop = (table.querySelector('thead th') as HTMLElement).getBoundingClientRect().bottom - box.top
    const rows = [...table.querySelectorAll('tbody tr:not([aria-hidden])')].map((row) => {
      const place = row.getBoundingClientRect()
      return { name: (row.querySelector('input') as HTMLInputElement).value, top: place.top - box.top, bottom: place.bottom - box.top }
    })
    return {
      scrollTop: scroller.scrollTop,
      scrollHeight: scroller.scrollHeight,
      clientHeight: scroller.clientHeight,
      viewTop,
      viewBottom: scroller.clientHeight,
      rows,
    }
  })
}

function inView(now: Shown) {
  return now.rows.filter((row) => row.bottom > now.viewTop && row.top < now.viewBottom)
}

function expectWhole(now: Shown, names: string[]) {
  const first = names.indexOf(now.rows[0].name)
  expect(now.rows.map((row) => row.name)).toEqual(names.slice(first, first + now.rows.length))
  now.rows.slice(1).forEach((row, index) => expect(Math.abs(row.top - now.rows[index].bottom)).toBeLessThanOrEqual(STEADY_WITHIN))
  const seen = inView(now)
  expect(seen.length).toBeGreaterThan(0)
  expect(seen[0].top).toBeLessThanOrEqual(now.viewTop + STEADY_WITHIN)
  const atEnd = seen.at(-1)?.name === names.at(-1)
  if (!atEnd) {
    expect(seen.at(-1)?.bottom ?? 0).toBeGreaterThanOrEqual(now.viewBottom - STEADY_WITHIN)
  }
}

function expectSteady(before: Shown, after: Shown, moved: number) {
  const places = new Map(before.rows.map((row) => [row.name, row.top]))
  const kept = after.rows.filter((row) => places.has(row.name))
  expect(kept.length).toBeGreaterThan(0)
  for (const row of kept) {
    expect(Math.abs(row.top - ((places.get(row.name) ?? 0) - moved))).toBeLessThanOrEqual(STEADY_WITHIN)
  }
}

async function scrollBy(page: Page, by: number) {
  await page.getByRole('table', { name: 'What can be backtested' }).evaluate((table, distance) => {
    ;(table.parentElement as HTMLElement).scrollTop += distance
  }, by)
}

async function scrollThrough(page: Page, names: string[], direction: 1 | -1) {
  const order = direction === 1 ? names : [...names].reverse()
  const visited: string[] = []
  let before = await shown(page)
  expectWhole(before, names)
  for (let steps = 0; steps < names.length * 4; steps += 1) {
    for (const row of direction === 1 ? inView(before) : [...inView(before)].reverse()) {
      if (!visited.includes(row.name)) {
        visited.push(row.name)
      }
    }
    const room = direction === 1 ? before.scrollHeight - before.clientHeight - before.scrollTop : before.scrollTop
    if (room <= 0) {
      break
    }
    const moved = direction * Math.min(Math.floor(before.clientHeight * STEP_OF_VIEW), room)
    await scrollBy(page, moved)
    const after = await shown(page)
    expectWhole(after, names)
    expectSteady(before, after, moved)
    before = after
  }
  expect(visited).toEqual(order)
}

async function filledCatalogue(ask: () => Promise<APIResponse>) {
  let held: Catalogue | null = null
  await expect(async () => {
    const served = (await (await patiently(ask)).json()) as Catalogue & { equity_days_unread?: number }
    expect(served.equity_days_unread ?? 0, 'days of stocks the server has not read yet').toBe(0)
    held = served
  }).toPass({ timeout: FILLED_WITHIN_MS })
  return held as unknown as Catalogue
}

async function openThePicker(page: Page) {
  await page.route('**/api/v1/market/underlyings*', async (route) => {
    await route.fulfill({ json: widened(await filledCatalogue(() => route.fetch())) })
  })
  await signedInAsAdmin(page)
  const real = await filledCatalogue(() => page.request.get('/api/v1/market/underlyings'))
  expect(real.underlyings.length).toBeGreaterThan(0)
  const catalogue = widened(real)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: real.underlyings[0].name, exact: true })).toBeVisible()
  return catalogue.underlyings.map((entry) => entry.name)
}

for (const viewport of [
  { width: 1280, height: 720 },
  { width: 375, height: 667 },
]) {
  test(`the instrument list scrolls through a catalogue of beonedge's size steadily, every row once and in order, at ${viewport.width} wide`, async ({
    page,
  }) => {
    test.setTimeout(SCROLLED_WITHIN_MS)
    await page.setViewportSize(viewport)
    const names = await openThePicker(page)
    await scrollThrough(page, names, 1)
    await scrollThrough(page, names, -1)
  })
}
