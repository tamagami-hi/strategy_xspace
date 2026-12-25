import { type Page, expect } from '@playwright/test'
import { type Made, idOf, test } from './steadyMade'
import { type TradesPart, csrfOf, openPart, signedInAsAdmin, patiently } from './support'

test.describe.configure({ mode: 'serial' })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

type Item = Record<string, unknown>

interface View {
  name: string
  shows: string
  empty: boolean
  long: boolean
  open: (page: Page, made: Made) => Promise<unknown>
}

interface Measured {
  end: number
  contentBottom: number
  panelHeight: number
  scrollsInside: boolean
  windowHeight: number
  panelTop: number
  barBottom: number
}

const WINDOWS = [
  { width: 1280, height: 800 },
  { width: 1280, height: 1200 },
  { width: 1920, height: 1080 },
  { width: 1920, height: 1200 },
]
const THEMES = ['dark', 'light'] as const
const MANY = 80
const FEW = 2
const WITHIN_REM = 0.1
const HALF = 0.5
const DAY_MS = 86_400_000
const A_PLAN = {
  name: 'the table-fill plan',
  instrument_kind: 'index_option',
  per_order_paise: 2000,
  pct: null,
  cap_paise: null,
  effective_from: '2026-07-23',
  note: null,
}

async function tab(page: Page, path: string, name: string) {
  await page.goto(path)
  await page.getByRole('tab', { name, exact: true }).click()
}

async function part(page: Page, path: string, name: TradesPart) {
  await page.goto(path)
  await openPart(page, name)
}

const NO_HOLIDAY = 'No holiday is entered, so the session holds work on every weekday.'
const NO_SPECIAL_SESSION = 'No special session is entered, so every day runs in the regular session in force.'

const VIEWS: readonly View[] = [
  { name: 'Sweeps', shows: 'Sweeps', empty: false, long: false, open: (page) => page.goto('/sweeps') },
  { name: 'Brokerage plans', shows: 'Brokerage plans', empty: false, long: false, open: (page) => page.goto('/admin/costs/plans') },
  { name: 'Shared with me, empty', shows: 'Nothing is shared with you', empty: true, long: false, open: (page) => page.goto('/shared') },
  { name: 'Holidays, empty', shows: NO_HOLIDAY, empty: true, long: false, open: (page) => page.goto('/admin/holidays') },
  {
    name: 'Special sessions, empty',
    shows: NO_SPECIAL_SESSION,
    empty: true,
    long: false,
    open: (page) => page.goto('/admin/special-sessions'),
  },
  { name: 'Runs', shows: 'Runs', empty: false, long: true, open: (page) => page.goto('/runs') },
  { name: 'Days', shows: 'Days', empty: false, long: true, open: (page, made) => part(page, made.run, 'Days') },
  { name: "A sweep's trials", shows: 'Trials', empty: false, long: true, open: (page, made) => tab(page, made.sweep, 'Summary') },
]

interface Served {
  path: RegExp
  count: number
  field: string
  copy: (first: Item, at: number) => Item
}

function dayAfter(date: unknown, at: number) {
  return new Date(Date.parse(String(date)) + at * DAY_MS).toISOString().slice(0, 10)
}

function keyed(key: string) {
  return (first: Item, at: number) => ({ ...first, [key]: typeof first[key] === 'number' ? at + 1 : `${String(first[key])}-${at}` })
}

const SERVED: readonly Served[] = [
  { path: /\/api\/v1\/sweeps\?limit=/, count: FEW, field: 'items', copy: keyed('id') },
  { path: /\/api\/v1\/admin\/brokerage-plans$/, count: FEW, field: 'items', copy: keyed('id') },
  { path: /\/api\/v1\/shared\?limit=/, count: 0, field: 'items', copy: keyed('run_id') },
  { path: /\/api\/v1\/admin\/holidays$/, count: 0, field: 'items', copy: keyed('id') },
  { path: /\/api\/v1\/admin\/special-sessions$/, count: 0, field: 'items', copy: keyed('id') },
  { path: /\/api\/v1\/runs\?limit=/, count: MANY, field: 'items', copy: keyed('id') },
  { path: /\/api\/v1\/runs\/[^/]+\/daily\?/, count: MANY, field: 'days', copy: (first, at) => ({ ...first, date: dayAfter(first.date, at) }) },
  { path: /\/api\/v1\/sweeps\/[^/]+\/trials\?/, count: MANY, field: 'items', copy: keyed('trial_index') },
]

async function servedAs(page: Page) {
  for (const each of SERVED) {
    await page.route(each.path, async (route) => {
      const answer = await route.fetch()
      const body = (await answer.json()) as Record<string, unknown>
      const first = (body[each.field] as Item[])[0] ?? {}
      const rows = Array.from({ length: each.count }, (_, at) => each.copy(first, at))
      await route.fulfill({ response: answer, json: { ...body, [each.field]: rows, next_cursor: null, total: each.count } })
    })
  }
}

async function aPlanEntered(page: Page) {
  const plans = (await (await patiently(() => page.request.get('/api/v1/admin/brokerage-plans'))).json()) as { items: Item[] }
  if (plans.items.some((plan) => plan.name === A_PLAN.name)) {
    return
  }
  const entered = await patiently(async () => page.request.post('/api/v1/admin/brokerage-plans', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: A_PLAN,
  }))
  expect(entered.status()).toBe(201)
}

function panelOf(page: Page, view: View) {
  return view.empty ? page.getByText(view.shows, { exact: true }) : page.getByRole('table', { name: view.shows })
}

async function shown(page: Page, view: View) {
  const panel = panelOf(page, view)
  await expect(panel).toBeVisible()
  if (view.long) {
    await expect(panel).toHaveAttribute('aria-rowcount', String(MANY + 1))
  }
  return panel
}

function measure(page: Page, view: View): Promise<Measured> {
  return panelOf(page, view).evaluate((element) => {
    window.scrollTo(0, (document.scrollingElement as HTMLElement).scrollHeight)
    const box = element.parentElement as HTMLElement
    const main = element.closest('main') as HTMLElement
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    return {
      end: (window.innerHeight - Number.parseFloat(getComputedStyle(main).paddingBottom)) / rem,
      contentBottom: (main.lastElementChild as HTMLElement).getBoundingClientRect().bottom / rem,
      panelHeight: box.getBoundingClientRect().height / rem,
      scrollsInside: box.scrollHeight > box.clientHeight + 1,
      windowHeight: window.innerHeight / rem,
      panelTop: box.getBoundingClientRect().top / rem,
      barBottom: (main.parentElement?.querySelector(':scope > header') as HTMLElement).getBoundingClientRect().bottom / rem,
    }
  })
}

function blank(measured: Measured) {
  return measured.end - measured.contentBottom
}

for (const size of WINDOWS) {
  test(`at ${size.width} by ${size.height}, no table leaves blank below its panel, short, empty or long, in each theme`, async ({
    page,
    made,
  }) => {
    await page.setViewportSize(size)
    await servedAs(page)
    await signedInAsAdmin(page)
    await aPlanEntered(page)
    expect(idOf(made.sweep)).not.toBe('')
    for (const view of VIEWS) {
      await view.open(page, made)
      await shown(page, view)
      for (const theme of THEMES) {
        await page.evaluate((each) => {
          document.documentElement.dataset.theme = each
        }, theme)
        await expect.poll(async () => Math.abs(blank(await measure(page, view))), { message: `${view.name} in ${theme}` }).toBeLessThanOrEqual(WITHIN_REM)
        const filled = await measure(page, view)
        console.log(
          `table fill ${view.name} at ${size.width} by ${size.height} in ${theme}: panel ${filled.panelHeight.toFixed(3)} rem, blank ${blank(filled).toFixed(3)} rem`,
        )
        expect(filled.scrollsInside, `${view.name}: scrolls inside only when long`).toBe(view.long)
        if (view.long) {
          expect(filled.panelHeight, `${view.name}: at least half the window`).toBeGreaterThanOrEqual(filled.windowHeight * HALF)
          expect(filled.panelTop, `${view.name}: at the page's end the table starts below the top bar`).toBeGreaterThanOrEqual(filled.barBottom - WITHIN_REM)
        }
      }
    }
  })
}
