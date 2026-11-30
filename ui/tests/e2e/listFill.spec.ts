import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, fromTheMenu, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

const WINDOWS = [
  { width: 1280, height: 800 },
  { width: 1280, height: 1200 },
]
const MANY = 80
const FEW = 2
const WITHIN_REM = 1
const LISTED_WITHIN_MS = 90_000
const SEEDED = 'the list-filling straddle'
const LISTS = [
  { menu: 'Analyses', table: 'Analyses', served: /\/api\/v1\/analyses\?/, key: 'id' },
  { menu: 'Runs', table: 'Runs', served: /\/api\/v1\/runs\?/, key: 'id' },
  { menu: 'Strategies', table: 'Strategies', served: /\/api\/v1\/strategies\?/, key: 'id' },
  { menu: 'Jobs', table: 'Jobs', served: /\/api\/v1\/jobs\?/, key: 'job_id' },
] as const

interface Served {
  items: Record<string, unknown>[]
  next_cursor: string | null
  total: number | null
}

interface Measured {
  bottom: number
  end: number
  scrollsInside: boolean
  headerTop: number
  boxTop: number
  pageHeight: number
  windowHeight: number
}

function widened(served: Served, key: string, count: number): Served {
  const first = served.items[0]
  const items = Array.from({ length: count }, (_, at) => ({ ...first, [key]: `${String(first[key])}-${at}` }))
  return { items, next_cursor: null, total: count }
}

async function servedAs(page: Page, count: number) {
  for (const list of LISTS) {
    await page.route(list.served, async (route) => {
      const answer = await route.fetch()
      await route.fulfill({ response: answer, json: widened((await answer.json()) as Served, list.key, count) })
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
      end: (window.innerHeight - Number.parseFloat(getComputedStyle(main).paddingBottom)) / rem,
      scrollsInside: box.scrollHeight > box.clientHeight,
      headerTop: header.getBoundingClientRect().top / rem,
      boxTop: box.getBoundingClientRect().top / rem,
      pageHeight: (document.scrollingElement as HTMLElement).scrollHeight,
      windowHeight: window.innerHeight,
    }
  })
}

function short(measured: Measured) {
  return Math.abs(measured.end - measured.bottom)
}

function headerDrift(measured: Measured) {
  return Math.abs(measured.headerTop - measured.boxTop)
}

async function shown(page: Page, list: (typeof LISTS)[number], count: number) {
  await fromTheMenu(page, list.menu)
  const table = page.getByRole('table', { name: list.table })
  await expect(table.getByRole('row').first()).toBeVisible()
  await expect
    .poll(async () => (await table.getAttribute('aria-rowcount')) ?? String(await table.getByRole('row').count()))
    .toBe(String(count + 1))
  return table
}

test('a run, its analysis and its strategy are there to be listed', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, SEEDED)
  const analyses = async () =>
    ((await (await page.request.get('/api/v1/analyses?limit=500')).json()) as Served).items.length
  await expect.poll(analyses, { timeout: LISTED_WITHIN_MS }).toBeGreaterThan(0)
})

for (const size of WINDOWS) {
  test(`at ${size.width} by ${size.height}, a long list's table reaches the window's bottom and scrolls inside, on Analyses, Runs, Strategies and Jobs`, async ({
    page,
  }) => {
    await page.setViewportSize(size)
    await servedAs(page, MANY)
    await signedInAsAdmin(page)
    for (const list of LISTS) {
      const table = await shown(page, list, MANY)
      await expect.poll(async () => short(await measure(page, list.table))).toBeLessThanOrEqual(WITHIN_REM)
      const filled = await measure(page, list.table)
      console.log(
        `list fill ${list.menu} at ${size.width} by ${size.height}: bottom ${filled.bottom.toFixed(3)} rem, window end less padding ${filled.end.toFixed(3)} rem, page ${filled.pageHeight} of ${filled.windowHeight}`,
      )
      expect(filled.scrollsInside).toBe(true)
      expect(filled.pageHeight).toBeLessThanOrEqual(filled.windowHeight)
      await table.evaluate((element) => {
        const box = element.parentElement as HTMLElement
        box.scrollTop = box.scrollHeight
      })
      await expect.poll(async () => headerDrift(await measure(page, list.table))).toBeLessThan(WITHIN_REM)
    }
  })
}

test("a short list's table is only as tall as its rows, on Analyses, Runs, Strategies and Jobs", async ({ page }) => {
  await page.setViewportSize(WINDOWS[0])
  await servedAs(page, FEW)
  await signedInAsAdmin(page)
  for (const list of LISTS) {
    await shown(page, list, FEW)
    const few = await measure(page, list.table)
    console.log(`list fill ${list.menu} with ${FEW} rows: bottom ${few.bottom.toFixed(3)} rem, window end less padding ${few.end.toFixed(3)} rem`)
    expect(few.scrollsInside).toBe(false)
    expect(few.end - few.bottom).toBeGreaterThan(WITHIN_REM)
    expect(few.pageHeight).toBeLessThanOrEqual(few.windowHeight)
  }
})
