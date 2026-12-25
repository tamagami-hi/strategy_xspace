import { signedInAsAdmin } from './support'
import { type Item, LONG, WIDTH_TEST_MS, WINDOW, type WidthView, heldSteady, part, scaled, widest } from './columnWidths'
import { test } from './steadyMade'

test.describe.configure({ mode: 'serial', timeout: WIDTH_TEST_MS })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

const DAY_MS = 86_400_000

function daysAfter(day: string, count: number) {
  return new Date(Date.parse(`${day}T00:00:00Z`) + count * DAY_MS).toISOString().slice(0, 10)
}

const VIEWS: readonly WidthView[] = [
  {
    name: 'Runs',
    table: 'Runs',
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
    table: 'Jobs',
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
    table: 'Events',
    served: /\/api\/v1\/runs\/[^/]+\/events\?/,
    base: (items) => items[0],
    row: (base, at, again) => ({
      ...base,
      ts: Number(base.ts) + at * 1_000,
      kind: widest(at, again) ? 'position_marked_overnight' : base.kind,
      detail: widest(at, again) ? { reason: LONG } : base.detail,
    }),
    open: (page, made) => part(page, made.run, 'Events'),
    refetch: 'focus',
    newestFirst: false,
  },
  {
    name: 'Charges',
    table: 'Charges',
    served: /\/api\/v1\/admin\/charges$/,
    base: (items) => items[0],
    row: (base, at, again) => ({
      ...base,
      id: at + 1,
      effective_from: daysAfter(String(base.effective_from), at),
      rate_pct: widest(at, again) ? '0.000000000123' : base.rate_pct,
      source: widest(at, again) ? LONG : base.source,
      note: widest(at, again) ? LONG : base.note,
    }),
    open: (page) => page.goto('/admin/costs/charges'),
    refetch: 'focus',
    newestFirst: false,
  },
]

test("no column of Runs, Jobs, Events or Charges moves as the table is scrolled top to end, read again and drawn in each theme", async ({
  page,
  made,
}) => {
  await page.setViewportSize(WINDOW)
  await signedInAsAdmin(page)
  for (const view of VIEWS) {
    await heldSteady(page, made, view)
  }
})
