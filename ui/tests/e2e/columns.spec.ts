import { type Locator, type Page, expect } from '@playwright/test'
import { READ_FRESH_MS } from '../../src/api/queryClient'
import { type Made, test } from './steadyMade'
import { signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

type Item = Record<string, unknown>

interface Served {
  items: Item[]
  next_cursor?: string | null
  total?: number | null
}

interface View {
  name: string
  served: RegExp
  base: (items: Item[]) => Item
  row: (base: Item, at: number, again: boolean) => Item
  open: (page: Page, made: Made) => Promise<unknown>
  refetch: 'focus' | 'poll'
  newestFirst: boolean
}

interface Reading {
  heads: number[]
  cols: number
  layout: string
  cut: string[]
  drawn: number[]
}

const WINDOW = { width: 1280, height: 800 }
const ROWS = 500
const WIDEST = [250, 499]
const LONG = 'a value longer than any other in its column, so an automatic layout would widen it, '.repeat(2)
const SCALE = 1_000_000
const WITHIN_REM = 0.01
const FRESH_MARGIN_MS = 1_000
const POSITIONS = ['top', 'half', 'end'] as const
const THEMES = ['dark', 'light'] as const

function widest(at: number, again: boolean) {
  return WIDEST.includes(at) || (again && at === 0)
}

function scaled(metrics: unknown) {
  if (metrics === null || typeof metrics !== 'object') {
    return metrics
  }
  const entries = Object.entries(metrics as Item).map(([key, metric]) => {
    const value = (metric as { value?: unknown } | null)?.value
    return typeof value === 'number' ? [key, { ...(metric as Item), value: value * SCALE }] : [key, metric]
  })
  return { ...Object.fromEntries(entries), labels: [LONG] }
}

async function tab(page: Page, made: Made, name: string) {
  await page.goto(made.run)
  await page.getByRole('tab', { name, exact: true }).click()
}

const VIEWS: readonly View[] = [
  {
    name: 'Runs',
    served: /\/api\/v1\/runs\?limit=/,
    base: (items) => items[0],
    row: (base, at, again) => {
      const wide = widest(at, again)
      const strategy = base.strategy as Item
      return {
        ...base,
        id: `${String(base.id)}-${at}`,
        name: wide ? LONG : base.name,
        status: wide ? 'cancelled' : 'done',
        strategy: { ...strategy, name: wide ? LONG : strategy.name },
        metrics: wide ? scaled(base.metrics) : base.metrics,
      }
    },
    open: (page) => page.goto('/runs'),
    refetch: 'focus',
    newestFirst: true,
  },
  {
    name: 'Jobs',
    served: /\/api\/v1\/jobs\?limit=/,
    base: (items) => items.find((job) => job.kind === 'builder_run') ?? items[0],
    row: (base, at, again) => {
      const cancellable = !again && at === 0
      return {
        ...base,
        job_id: `${String(base.job_id)}-${at}`,
        status: cancellable ? 'queued' : 'done',
        started_ts: cancellable ? null : base.started_ts,
        finished_ts: cancellable ? null : base.finished_ts,
        error: widest(at, again) ? LONG : base.error,
      }
    },
    open: (page) => page.goto('/jobs'),
    refetch: 'poll',
    newestFirst: true,
  },
  {
    name: 'Events',
    served: /\/api\/v1\/runs\/[^/]+\/events\?/,
    base: (items) => items[0],
    row: (base, at, again) => ({
      ...base,
      ts: Number(base.ts) + at * 1_000,
      kind: widest(at, again) ? 'position_marked_overnight' : base.kind,
      detail: widest(at, again) ? { reason: LONG } : base.detail,
    }),
    open: (page, made) => tab(page, made, 'Events'),
    refetch: 'focus',
    newestFirst: false,
  },
  {
    name: 'Charges',
    served: /\/api\/v1\/admin\/charges$/,
    base: (items) => items[0],
    row: (base, at, again) => ({
      ...base,
      id: at + 1,
      rate_pct: widest(at, again) ? '0.000000000123' : base.rate_pct,
      source: widest(at, again) ? LONG : base.source,
      note: widest(at, again) ? LONG : base.note,
    }),
    open: (page) => page.goto('/admin/costs/charges'),
    refetch: 'focus',
    newestFirst: false,
  },
]

async function servedWide(page: Page, view: View) {
  const calls = { count: 0 }
  await page.route(view.served, async (route) => {
    const answer = await route.fetch()
    const body = (await answer.json()) as Served
    const again = calls.count > 0
    calls.count += 1
    const base = view.base(body.items)
    const items = Array.from({ length: ROWS }, (_, at) => view.row(base, view.newestFirst ? ROWS - 1 - at : at, again))
    await route.fulfill({ response: answer, json: { ...body, items, next_cursor: null, total: ROWS } })
  })
  return calls
}

function read(table: Locator): Promise<Reading> {
  return table.evaluate((element) => {
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    const heads = [...element.querySelectorAll<HTMLElement>('thead th')]
    return {
      heads: heads.map((head) => head.getBoundingClientRect().width / rem),
      cols: element.querySelectorAll('colgroup > col').length,
      layout: getComputedStyle(element).tableLayout,
      cut: heads.filter((head) => head.scrollWidth > head.clientWidth).map((head) => head.textContent ?? ''),
      drawn: [...element.querySelectorAll('tbody tr[aria-rowindex]')].map((row) => Number(row.getAttribute('aria-rowindex')) - 2),
    }
  })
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

async function refetched(page: Page, view: View, calls: { count: number }) {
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

test("no column of Runs, Jobs, Events or Charges moves as the table is scrolled top to end, read again and drawn in each theme", async ({
  page,
  made,
}) => {
  await page.setViewportSize(WINDOW)
  await signedInAsAdmin(page)
  for (const view of VIEWS) {
    const calls = await servedWide(page, view)
    await view.open(page, made)
    const table = page.getByRole('table', { name: view.name })
    await expect(table).toHaveAttribute('aria-rowcount', String(ROWS + 1))
    const readings: Reading[] = []
    for (const where of POSITIONS) {
      await scrolledTo(table, where)
      readings.push(await read(table))
    }
    expect(readings[1].drawn, `${view.name}: the middle's widest row is drawn halfway`).toContain(WIDEST[0])
    expect(readings[2].drawn, `${view.name}: the last, widest row is drawn at the end`).toContain(WIDEST[1])
    await refetched(page, view, calls)
    await expect(table).toHaveAttribute('aria-rowcount', String(ROWS + 1))
    readings.push(await read(table))
    await scrolledTo(table, 'top')
    readings.push(await read(table))
    for (const theme of THEMES) {
      await page.evaluate((each) => {
        document.documentElement.dataset.theme = each
      }, theme)
      readings.push(await read(table))
    }
    const moved = moves(readings)
    const counts = [...new Set(readings.map((reading) => reading.heads.length))].join(' and ')
    console.log(`columns ${view.name}: ${counts} columns, largest move ${Math.max(...moved).toFixed(3)} rem`)
    expect.soft(readings.map((reading) => reading.heads.length), `${view.name}: the same columns at every reading`).toEqual(readings.map(() => readings[0].heads.length))
    expect.soft(Math.max(...moved), `${view.name}: no column moves`).toBeLessThanOrEqual(WITHIN_REM)
    for (const reading of readings) {
      expect.soft(reading.cols, `${view.name}: one col per column`).toBe(reading.heads.length)
      expect.soft(reading.layout, `${view.name}: a fixed layout`).toBe('fixed')
      expect.soft(reading.cut, `${view.name}: no header cut short`).toEqual([])
    }
    await page.unrouteAll({ behavior: 'ignoreErrors' })
  }
})
