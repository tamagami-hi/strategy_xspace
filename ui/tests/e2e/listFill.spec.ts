import { type Page, expect } from '@playwright/test'
import { type Made, test } from './steadyMade'
import { csrfOf, fromTheMenu, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

const WINDOWS = [
  { width: 1280, height: 800 },
  { width: 1280, height: 1200 },
]
const TALL = WINDOWS[1]
const SHORT = { width: 1280, height: 500 }
const LEAST_ROOM_REM = 15
const ROUNDING_REM = 0.1
const MANY = 80
const FEW = 2
const WITHIN_REM = 1
const MORE_PAGES = 'the next page'
const AN_EVENT = { date: '2026-11-02', kind: 'other', description: 'a list-filling event', source: 'e2e' }

interface View {
  name: string
  table: string
  served: RegExp
  key: string
  paged: boolean
  open: (page: Page, made: Made) => Promise<unknown>
}

function listed(menu: string, table: string, served: RegExp, key = 'id'): View {
  return { name: menu, table, served, key, paged: false, open: (page) => fromTheMenu(page, menu) }
}

function administered(menu: string, table: string, served: RegExp, key = 'id'): View {
  return { name: menu, table, served, key, paged: true, open: (page) => fromTheMenu(page, menu) }
}

const LISTS: readonly View[] = [
  listed('Analyses', 'Analyses', /\/api\/v1\/analyses\?/),
  listed('Runs', 'Runs', /\/api\/v1\/runs\?/),
  listed('Strategies', 'Strategies', /\/api\/v1\/strategies\?/),
  listed('Jobs', 'Jobs', /\/api\/v1\/jobs\?limit=/, 'job_id'),
]

const FOLLOWED: readonly View[] = [
  {
    name: "A sweep's trials",
    table: 'Trials',
    served: /\/api\/v1\/sweeps\/[^/]+\/trials\?/,
    key: 'trial_index',
    paged: false,
    open: (page, made) => page.goto(made.sweep),
  },
  administered('Audit', 'Audit log', /\/api\/v1\/admin\/audit\?/),
  administered('Events', 'Market events', /\/api\/v1\/admin\/market-events\?/),
  administered('All jobs', 'All jobs', /\/api\/v1\/admin\/jobs\?/, 'job_id'),
]

interface Served {
  items: Record<string, unknown>[]
  next_cursor: string | null
  total: number | null
}

interface Measured {
  bottom: number
  contentBottom: number
  end: number
  scrollsInside: boolean
  headerTop: number
  headerHeight: number
  scrollPadding: number
  boxTop: number
  boxHeight: number
  pageHeight: number
  windowHeight: number
}

function copied(first: Record<string, unknown>, key: string, at: number) {
  return { ...first, [key]: typeof first[key] === 'number' ? at : `${String(first[key])}-${at}` }
}

function widened(served: Served, view: View, count: number): Served {
  const items = Array.from({ length: count }, (_, at) => copied(served.items[0], view.key, at))
  return { items, next_cursor: view.paged ? MORE_PAGES : null, total: view.paged ? null : count }
}

async function servedAs(page: Page, views: readonly View[], count: number) {
  for (const view of views) {
    await page.route(view.served, async (route) => {
      const answer = await route.fetch()
      await route.fulfill({ response: answer, json: widened((await answer.json()) as Served, view, count) })
    })
  }
}

function measure(page: Page, table: string): Promise<Measured> {
  return page.getByRole('table', { name: table }).evaluate((element) => {
    const box = element.parentElement as HTMLElement
    const main = element.closest('main') as HTMLElement
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    const header = element.querySelector('th') as HTMLElement
    return {
      bottom: box.getBoundingClientRect().bottom / rem,
      contentBottom: (main.lastElementChild as HTMLElement).getBoundingClientRect().bottom / rem,
      end: (window.innerHeight - Number.parseFloat(getComputedStyle(main).paddingBottom)) / rem,
      scrollsInside: box.scrollHeight > box.clientHeight,
      headerTop: header.getBoundingClientRect().top / rem,
      headerHeight: header.getBoundingClientRect().height / rem,
      scrollPadding: Number.parseFloat(getComputedStyle(box).scrollPaddingTop) / rem,
      boxTop: box.getBoundingClientRect().top / rem,
      boxHeight: box.getBoundingClientRect().height / rem,
      pageHeight: (document.scrollingElement as HTMLElement).scrollHeight,
      windowHeight: window.innerHeight,
    }
  })
}

function short(measured: Measured) {
  return Math.abs(measured.end - measured.bottom)
}

function contentShort(measured: Measured) {
  return Math.abs(measured.end - measured.contentBottom)
}

function headerDrift(measured: Measured) {
  return Math.abs(measured.headerTop - measured.boxTop)
}

function line(view: View, size: { width: number; height: number }, measured: Measured) {
  const [bottom, content, end] = [measured.bottom, measured.contentBottom, measured.end].map((each) => each.toFixed(3))
  return `list fill ${view.name} at ${size.width} by ${size.height}: table bottom ${bottom} rem, page content bottom ${content} rem, window end less padding ${end} rem, page ${measured.pageHeight} of ${measured.windowHeight}`
}

async function shown(page: Page, made: Made, view: View, count: number) {
  await view.open(page, made)
  const table = page.getByRole('table', { name: view.table })
  await expect(table.getByRole('row').first()).toBeVisible()
  await expect
    .poll(async () => (await table.getAttribute('aria-rowcount')) ?? String(await table.getByRole('row').count()))
    .toBe(String(count + 1))
  return table
}

async function scrolledToItsEnd(page: Page, view: View) {
  await page.getByRole('table', { name: view.table }).evaluate((element) => {
    const box = element.parentElement as HTMLElement
    box.scrollTop = box.scrollHeight
  })
  await expect.poll(async () => headerDrift(await measure(page, view.table))).toBeLessThan(WITHIN_REM)
  const scrolled = await measure(page, view.table)
  expect(scrolled.scrollPadding, `${view.name}: a row scrolled to clears the sticky header`).toBeGreaterThanOrEqual(scrolled.headerHeight)
}

async function anEventEntered(page: Page) {
  const events = (await (await page.request.get('/api/v1/admin/market-events?limit=1')).json()) as Served
  if (events.items.length > 0) {
    return
  }
  const entered = await page.request.post('/api/v1/admin/market-events', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: AN_EVENT,
  })
  expect(entered.status()).toBe(201)
}

for (const size of WINDOWS) {
  test(`at ${size.width} by ${size.height}, a long list's table reaches the window's bottom and scrolls inside, on Analyses, Runs, Strategies and Jobs`, async ({
    page,
    made,
  }) => {
    await page.setViewportSize(size)
    await servedAs(page, LISTS, MANY)
    await signedInAsAdmin(page)
    for (const view of LISTS) {
      await shown(page, made, view, MANY)
      await expect.poll(async () => short(await measure(page, view.table))).toBeLessThanOrEqual(WITHIN_REM)
      const filled = await measure(page, view.table)
      console.log(line(view, size, filled))
      expect(filled.scrollsInside).toBe(true)
      expect(filled.pageHeight).toBeLessThanOrEqual(filled.windowHeight)
      await scrolledToItsEnd(page, view)
    }
  })
}

test("at 1280 by 1200, a sweep's trials and the admin audit, events and jobs lists reach the window's bottom less what follows them", async ({
  page,
  made,
}) => {
  await page.setViewportSize(TALL)
  await servedAs(page, FOLLOWED, MANY)
  await signedInAsAdmin(page)
  await anEventEntered(page)
  for (const view of FOLLOWED) {
    await shown(page, made, view, MANY)
    if (view.paged) {
      await expect(page.getByRole('button', { name: 'Show more' })).toBeVisible()
    }
    await expect.poll(async () => contentShort(await measure(page, view.table))).toBeLessThanOrEqual(WITHIN_REM)
    const filled = await measure(page, view.table)
    console.log(line(view, TALL, filled))
    expect(filled.scrollsInside).toBe(true)
    expect(filled.pageHeight).toBeLessThanOrEqual(filled.windowHeight)
    await scrolledToItsEnd(page, view)
  }
})

test("a short list's table is only as tall as its rows, on Analyses, Runs, Strategies and Jobs", async ({ page, made }) => {
  await page.setViewportSize(WINDOWS[0])
  await servedAs(page, LISTS, FEW)
  await signedInAsAdmin(page)
  for (const view of LISTS) {
    await shown(page, made, view, FEW)
    const few = await measure(page, view.table)
    console.log(line(view, WINDOWS[0], few))
    expect(few.scrollsInside).toBe(false)
    expect(few.end - few.bottom).toBeGreaterThan(WITHIN_REM)
    expect(few.pageHeight).toBeLessThanOrEqual(few.windowHeight)
  }
})

function keptHeight(measured: Measured) {
  return Math.max(measured.end - measured.boxTop, LEAST_ROOM_REM)
}

test("at 1280 by 500, a long list keeps its room or 15 rem, whichever is larger, and the page scrolls to the list's end", async ({
  page,
  made,
}) => {
  await page.setViewportSize(SHORT)
  const analyses = LISTS[0]
  await servedAs(page, [analyses], MANY)
  await signedInAsAdmin(page)
  await shown(page, made, analyses, MANY)
  await expect
    .poll(async () => {
      const measured = await measure(page, analyses.table)
      return Math.abs(measured.boxHeight - keptHeight(measured))
    })
    .toBeLessThan(ROUNDING_REM)
  const held = await measure(page, analyses.table)
  const floored = held.end - held.boxTop < LEAST_ROOM_REM
  expect(held.pageHeight > held.windowHeight, 'the page scrolls while 15 rem holds the table taller than its room').toBe(floored)
  await page.evaluate(() => window.scrollTo(0, (document.scrollingElement as HTMLElement).scrollHeight))
  const ended = await measure(page, analyses.table)
  const room = (held.end - held.boxTop).toFixed(3)
  console.log(`${line(analyses, SHORT, ended)}, table ${ended.boxHeight.toFixed(3)} rem, room ${room} rem`)
  expect(Math.abs(ended.boxHeight - keptHeight(held))).toBeLessThan(ROUNDING_REM)
  expect(short(ended)).toBeLessThanOrEqual(WITHIN_REM)
  expect(ended.scrollsInside).toBe(true)
})
