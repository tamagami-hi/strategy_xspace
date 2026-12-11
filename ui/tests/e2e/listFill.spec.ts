import { type Page, expect } from '@playwright/test'
import { type Made, test } from './steadyMade'
import { csrfOf, fromTheMenu, signedInAsAdmin, patiently } from './support'
import { framesSeen, heightsOnceShown, mostOverflow, watchTheFrames } from './framesSeen'

test.describe.configure({ mode: 'serial' })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

const WINDOWS = [
  { width: 1280, height: 800 },
  { width: 1280, height: 1200 },
]
const FOLLOWED_WINDOWS = [
  { width: 1280, height: 800 },
  { width: 1280, height: 1200 },
  { width: 1920, height: 1080 },
  { width: 1920, height: 1200 },
]
const THEMES = ['dark', 'light'] as const
const STORED_THEME = 'ssp-theme'
const SHORT = { width: 1280, height: 500 }
const LEAST_WINDOW_SHARE = 0.5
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
  windowRem: number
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
  barBottom: number
  scrolled: number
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
      windowRem: window.innerHeight / rem,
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
      barBottom: (main.parentElement?.querySelector(':scope > header') as HTMLElement).getBoundingClientRect().bottom / rem,
      scrolled: window.scrollY / rem,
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
  const events = (await (await patiently(() => page.request.get('/api/v1/admin/market-events?limit=1'))).json()) as Served
  if (events.items.length > 0) {
    return
  }
  const entered = await patiently(async () => page.request.post('/api/v1/admin/market-events', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: AN_EVENT,
  }))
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

async function atThePageEnd(page: Page, table: string) {
  await page.evaluate(() => window.scrollTo(0, (document.scrollingElement as HTMLElement).scrollHeight))
  return measure(page, table)
}

function firstWindowRoom(measured: Measured) {
  return measured.end - measured.boxTop - measured.scrolled - (measured.contentBottom - measured.bottom)
}

async function themed(page: Page, theme: (typeof THEMES)[number]) {
  await page.evaluate(([key, each]) => localStorage.setItem(key, each), [STORED_THEME, theme])
  await page.reload()
}

async function filledAsItsRoomAllows(page: Page, view: View, size: { width: number; height: number }) {
  const arrived = await measure(page, view.table)
  if (firstWindowRoom(arrived) >= arrived.windowRem * LEAST_WINDOW_SHARE) {
    await expect.poll(async () => contentShort(await measure(page, view.table))).toBeLessThanOrEqual(WITHIN_REM)
    const filled = await measure(page, view.table)
    console.log(`${line(view, size, filled)}, fits the window`)
    expect(filled.pageHeight, `${view.name}: the page fits the window, unscrolled`).toBeLessThanOrEqual(filled.windowHeight)
    return { filled, fits: true }
  }
  await expect.poll(async () => contentShort(await atThePageEnd(page, view.table))).toBeLessThanOrEqual(WITHIN_REM)
  const filled = await atThePageEnd(page, view.table)
  console.log(`${line(view, size, filled)}, one window under the bar`)
  expect(filled.boxTop, `${view.name}: at the page's end the table starts below the top bar`).toBeGreaterThanOrEqual(filled.barBottom - ROUNDING_REM)
  return { filled, fits: false }
}

for (const size of FOLLOWED_WINDOWS) {
  test(`at ${size.width} by ${size.height}, the admin audit, events and jobs lists reach the window's bottom less what follows them and keep still as their rows arrive, in each theme`, async ({
    page,
    made,
  }) => {
    await page.setViewportSize(size)
    await servedAs(page, FOLLOWED, MANY)
    await signedInAsAdmin(page)
    await anEventEntered(page)
    for (const theme of THEMES) {
      await themed(page, theme)
      for (const view of FOLLOWED) {
        await watchTheFrames(page, view.table)
        await shown(page, made, view, MANY)
        await expect(page.getByRole('button', { name: 'Show more' })).toBeVisible()
        const { filled, fits } = await filledAsItsRoomAllows(page, view, size)
        const frames = await framesSeen(page)
        expect(filled.scrollsInside).toBe(true)
        expect(filled.boxHeight).toBeGreaterThanOrEqual(filled.windowRem * LEAST_WINDOW_SHARE)
        expect(heightsOnceShown(frames), `${view.name} in ${theme}: one table height from its first frame with rows`).toHaveLength(1)
        if (fits) {
          expect(mostOverflow(frames), `${view.name} in ${theme}: no frame is taller than the window`).toBe(0)
        }
        await scrolledToItsEnd(page, view)
      }
    }
  })
}

test("a short list's panel stretches to the window's bottom, its blank inside it, on Analyses, Runs, Strategies and Jobs", async ({
  page,
  made,
}) => {
  await page.setViewportSize(WINDOWS[0])
  await servedAs(page, LISTS, FEW)
  await signedInAsAdmin(page)
  for (const view of LISTS) {
    await shown(page, made, view, FEW)
    await expect.poll(async () => short(await measure(page, view.table))).toBeLessThanOrEqual(WITHIN_REM)
    const few = await measure(page, view.table)
    console.log(line(view, WINDOWS[0], few))
    expect(few.scrollsInside).toBe(false)
    expect(few.pageHeight).toBeLessThanOrEqual(few.windowHeight)
  }
})

test("at 1280 by 500, a long list is at least half the window tall and reaches the window's bottom once the page is scrolled to its end", async ({
  page,
  made,
}) => {
  await page.setViewportSize(SHORT)
  const analyses = LISTS[0]
  await servedAs(page, [analyses], MANY)
  await signedInAsAdmin(page)
  await shown(page, made, analyses, MANY)
  await expect.poll(async () => short(await atThePageEnd(page, analyses.table))).toBeLessThanOrEqual(WITHIN_REM)
  const ended = await atThePageEnd(page, analyses.table)
  console.log(`${line(analyses, SHORT, ended)}, table ${ended.boxHeight.toFixed(3)} rem`)
  expect(ended.boxHeight).toBeGreaterThanOrEqual(ended.windowRem * LEAST_WINDOW_SHARE - ROUNDING_REM)
  expect(ended.scrollsInside).toBe(true)
})
