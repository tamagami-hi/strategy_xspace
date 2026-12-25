import { type Page, expect } from '@playwright/test'
import { READ_FRESH_MS } from '../../src/api/queryClient'
import { ADMIN, TRADES_PARTS, choosePart, openPart } from './support'
import {
  DESKTOP,
  LONG_TASK_LIMIT_MS,
  afterTwoFrames,
  PHONE,
  answerFixed,
  forget,
  holdActive,
  jobEventsEvery,
  measured,
  report,
  reportChange,
  reportPolls,
  settle,
  slowAnswers,
  throughChange,
  throughPolls,
  watchFrames,
} from './steadiness'
import {
  ACTIVE_JOBS_PAGE,
  aJobRunning,
  idOf,
  menuLinks,
  oneJobRunning,
  running,
  signedInWatched,
  test,
  theMade,
  throughTheMenu,
} from './steadyMade'

const RUN_TABS = ['Trades', 'When it works', 'Risk and confidence', 'Costs and margin', 'All figures', 'Summary']
const EVENTS_EVERY_MS = 1_500
const FIRST_JOBS_PAGE = /\/api\/v1\/jobs\?limit=100$/
const FRESH_MARGIN_MS = 500

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

test('a run, a sweep and an analysis to watch', async ({ made }) => {
  expect(made.sweep).not.toBe('/sweeps/')
  expect(made.analysis).not.toBe('/analyses/')
})

for (const [label, viewport] of [
  ['desktop', DESKTOP],
  ['375 wide', PHONE],
] as const) {
  const phone = viewport === PHONE

  test(`a first visit keeps still at ${label}, before the fonts are cached`, async ({ browser }) => {
    const context = await browser.newContext({ viewport })
    const page = await context.newPage()
    await watchFrames(page)
    await slowAnswers(page, /./)
    await page.goto('/')
    await expect(page).toHaveURL(/\/login$/)
    report(await measured(page, `${label} first load /login`))
    await page.getByLabel('Username').fill(ADMIN.username)
    await page.getByLabel('Password').fill(ADMIN.password)
    await page.getByRole('button', { name: 'Sign in' }).click()
    await expect(page.getByRole('banner')).toBeVisible()
    await afterTwoFrames(page)
    await forget(page)
    await expect(page.getByRole('heading', { level: 1, name: 'Home' })).toBeVisible()
    report(await measured(page, `${label} sign-in to /, from the shell's first frame`))
    await context.close()
  })

  test(`every page of the menu keeps still at ${label}`, async ({ page }) => {
    test.setTimeout(180_000)
    await signedInWatched(page, viewport, true)
    const links = await menuLinks(page, phone)
    expect(links.length).toBeGreaterThan(10)
    for (const { href } of links) {
      await page.goto(href)
      report(await measured(page, `${label} load ${href}`))
    }
    await page.goto('/')
    await measured(page, 'start')
    for (const { name, href } of links.toReversed()) {
      await throughTheMenu(page, name, phone)
      report(await measured(page, `${label} menu ${href}`))
    }
  })

  test(`the pages of a run, a strategy, a sweep and an analysis keep still at ${label}`, async ({ page }) => {
    test.setTimeout(180_000)
    await signedInWatched(page, viewport, true)
    const made = await theMade(page)
    const setup = `?strategy=${made.strategy}&version=${made.version}`
    for (const path of [
      `/strategies/${made.strategy}`,
      '/strategies/new',
      `/runs/new${setup}`,
      `/sweeps/new${setup}`,
      made.sweep,
      made.analysis,
      made.run,
    ]) {
      await page.goto(path)
      report(await measured(page, `${label} load ${path}`))
    }
    for (const tab of RUN_TABS) {
      await forget(page)
      await page.getByRole('tab', { name: tab }).click()
      report(await measured(page, `${label} run tab ${tab}`))
    }
    await page.getByRole('tab', { name: 'Trades' }).click()
    await settle(page)
    for (const part of TRADES_PARTS) {
      await forget(page)
      await choosePart(page, part)
      report(await measured(page, `${label} run tab Trades, ${part}`))
    }
  })
}

test('at 375 wide every page of the menu begins at one height, its title inside the page', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInWatched(page, PHONE)
  const links = await menuLinks(page, true)
  const tops: Record<string, string[]> = {}
  for (const { href } of links) {
    await page.goto(href)
    await settle(page)
    const top = await page.getByRole('main').evaluate((main) => Math.round(main.getBoundingClientRect().top + window.scrollY))
    tops[top] = [...(tops[top] ?? []), href]
    expect.soft(await page.getByRole('banner').getByRole('heading', { level: 1 }).count(), `${href} has no title in the top bar`).toBe(0)
  }
  expect(Object.keys(tops), JSON.stringify(tops)).toHaveLength(1)
})

test('the jobs list and the job indicator keep their content through two polls', async ({ page }) => {
  await signedInWatched(page)
  await holdActive(page, FIRST_JOBS_PAGE, aJobRunning)
  await holdActive(page, ACTIVE_JOBS_PAGE, oneJobRunning)
  await page.goto('/jobs')
  await expect(page.getByRole('link', { name: '1 running' })).toBeVisible()
  reportPolls(await throughPolls(page, 'jobs', /\/api\/v1\/jobs\?limit=100/))
  await page.goto('/runs')
  reportPolls(await throughPolls(page, 'job indicator on /runs', ACTIVE_JOBS_PAGE))
})

test('a finished run keeps its charts through the refreshes a running job brings', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInWatched(page)
  await holdActive(page, ACTIVE_JOBS_PAGE, oneJobRunning)
  await jobEventsEvery(page, EVENTS_EVERY_MS)
  await holdActive(page, /\/api\/v1\/analyses\/[^/]+$/, running)
  const made = await theMade(page)
  await page.goto(made.run)
  const run = idOf(made.run)
  reportPolls(await throughPolls(page, 'run tab Summary', new RegExp(`/api/v1/runs/${run}/equity`)))
  for (const tab of ['Trades', 'When it works', 'Risk and confidence', 'Costs and margin', 'All figures']) {
    await page.getByRole('tab', { name: tab }).click()
    reportPolls(await throughPolls(page, `run tab ${tab}`, new RegExp(`/api/v1/runs/${run}/daily`)))
  }
  for (const part of TRADES_PARTS) {
    await openPart(page, part)
    reportPolls(await throughPolls(page, `run tab Trades, ${part}`, new RegExp(`/api/v1/runs/${run}/daily`)))
  }
})

test('a running run, a running sweep and a running analysis keep still through two polls', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInWatched(page)
  const made = await theMade(page)
  for (const [what, path] of [
    ['run', made.run],
    ['sweep', made.sweep],
    ['analysis', made.analysis],
  ] as const) {
    const polled = new RegExp(`/api/v1${path}$`)
    await holdActive(page, polled, running)
    await page.goto(path)
    reportPolls(await throughPolls(page, `running ${what}`, polled))
  }
})

test('the watched lot refresh keeps still through two polls', async ({ page }) => {
  await signedInWatched(page)
  await answerFixed(page, /\/api\/v1\/admin\/market\/lot-refresh$/, { job_id: 'the-steady-refresh' })
  const queued = /\/api\/v1\/admin\/jobs\?limit=100&status=queued/
  await answerFixed(page, queued, {
    items: [{ job_id: 'the-steady-refresh', status: 'queued', starts_after_ts: null }],
    next_cursor: null,
  })
  await page.goto('/admin/market')
  await page.getByRole('button', { name: 'Queue a lot refresh' }).click()
  await page.getByRole('alertdialog').getByRole('button').first().click()
  await expect(page.getByRole('status').filter({ hasText: 'The lot refresh is queued' })).toBeVisible()
  reportPolls(await throughPolls(page, 'watched lot refresh', queued))
})

test('the watch sees the charts drawn again when a poll brings new data', async ({ page }) => {
  test.setTimeout(60_000)
  await signedInWatched(page)
  await holdActive(page, ACTIVE_JOBS_PAGE, oneJobRunning)
  await jobEventsEvery(page, EVENTS_EVERY_MS)
  let served = 0
  await page.route(/\/api\/v1\/runs\/[^/]+\/(equity|daily)/, async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { points?: { equity_paise: number }[]; days?: { net_pnl_paise: number }[] }
    served += 1
    const nudged = <T extends object>(rows: T[] | undefined, key: keyof T) =>
      rows?.map((row, at) => (at === 0 ? { ...row, [key]: Number(row[key]) + served } : row))
    await route.fulfill({ response, json: { ...body, points: nudged(body.points, 'equity_paise'), days: nudged(body.days, 'net_pnl_paise') } })
  })
  const made = await theMade(page)
  await page.goto(made.run)
  const run = idOf(made.run)
  const equity = await throughPolls(page, 'control: Summary, new equity', new RegExp(`/api/v1/runs/${run}/equity`))
  expect(equity.draws, 'the equity chart is drawn again').toBeGreaterThan(0)
  await page.getByRole('tab', { name: 'Risk and confidence' }).click()
  const daily = await throughPolls(page, 'control: Risk and confidence, new days', new RegExp(`/api/v1/runs/${run}/daily`))
  expect(daily.chart, 'the Plotly charts are drawn again').toBeGreaterThan(0)
})

test('a new view or a new trade filter keeps the shown numbers until its own arrive', async ({ page }) => {
  test.setTimeout(60_000)
  await signedInWatched(page, DESKTOP, true)
  const made = await theMade(page)
  await page.goto(made.run)
  await expect(page.getByText(/^An adjustment: slippage 1\.5%/)).toBeVisible()
  reportChange(
    await throughChange(page, 'the view chosen', '[aria-label="The result in figures"]', async () => {
      await page.getByRole('button', { name: 'Choose the view' }).click()
      await page.getByRole('menuitemradio', { name: /^Base view/ }).click()
      await expect(page.getByText("The base view: the strategy's own filters and slippage percentage")).toBeVisible()
    }),
  )
  await page.getByRole('tab', { name: 'Trades' }).click()
  const trades = page.getByRole('region', { name: 'Trades' })
  await expect(trades.getByRole('cell', { name: /exit time/ }).first()).toBeVisible()
  reportChange(
    await throughChange(page, 'a trade filter', 'section[aria-label="Trades"] table', async () => {
      await trades.getByRole('button', { name: 'Filter' }).click()
      await trades.getByRole('group', { name: 'DTE' }).getByLabel('0', { exact: true }).check()
      await expect(trades.getByText(/^The filter keeps \d+ trades?/)).toBeVisible()
    }),
  )
})

const CHART_BUNDLES = 'plotly-(cartesian|finance|gl2d)\\.min-'
const PRELOADED_WITHIN_MS = 30_000

async function chartsPreloaded(page: Page) {
  await expect
    .poll(
      () =>
        page.evaluate(
          (pattern) => performance.getEntriesByType('resource').filter((entry) => new RegExp(pattern).test(entry.name)).length,
          CHART_BUNDLES,
        ),
      { timeout: PRELOADED_WITHIN_MS, message: 'the chart bundles load while the app is idle' },
    )
    .toBe(3)
  await settle(page)
}

async function plotsDrawn(page: Page, least: number) {
  await expect
    .poll(() => page.locator('main .js-plotly-plot').count(), { message: `at least ${least} Plotly charts drawn` })
    .toBeGreaterThanOrEqual(least)
}

const FIRST_CHART_LIMIT_MS = Number(process.env.SSP_E2E_FIRST_CHART_LIMIT_MS ?? LONG_TASK_LIMIT_MS)

function reportFirstChart(visit: Awaited<ReturnType<typeof measured>>) {
  report(visit)
  expect.soft(visit.longest, `the longest task on ${visit.where}`).toBeLessThan(FIRST_CHART_LIMIT_MS)
}

test(`a page draws its first chart with no long task over ${FIRST_CHART_LIMIT_MS} ms`, async ({ page }) => {
  test.setTimeout(150_000)
  await signedInWatched(page)
  const made = await theMade(page)
  await chartsPreloaded(page)
  await throughTheMenu(page, 'Runs', false)
  await page.locator(`main a[href="${made.run}"]`).first().click()
  await expect(page.getByRole('tab', { name: 'Costs and margin' })).toBeVisible()
  reportFirstChart(await measured(page, 'first chart: run Summary'))
  await forget(page)
  await page.getByRole('tab', { name: 'Costs and margin' }).click()
  await plotsDrawn(page, 2)
  reportFirstChart(await measured(page, 'first chart: run Costs and margin'))
  await page.getByRole('tab', { name: 'All figures' }).click()
  await settle(page)
  await forget(page)
  await page.getByRole('link', { name: 'Open this analysis' }).click()
  await plotsDrawn(page, 1)
  reportFirstChart(await measured(page, 'first chart: analysis'))
  await throughTheMenu(page, 'Sweeps', false)
  await page.locator(`main a[href="${made.sweep}"]`).first().click()
  await page.getByRole('tab', { name: 'Analysis' }).click()
  await plotsDrawn(page, 1)
  reportFirstChart(await measured(page, 'first chart: sweep Analysis'))
})

function idleJobs(body: Record<string, unknown>) {
  const items = body.items as Record<string, unknown>[]
  return { ...body, items: items.map((job) => ({ ...job, status: 'done' })) }
}

async function headerActions(page: Page) {
  return page.locator('header').locator('button, select, a:not([href="/jobs"])').evaluateAll((found) =>
    found.map((node) => {
      const box = node.getBoundingClientRect()
      return `${Math.round(box.x)},${Math.round(box.y)} ${Math.round(box.width)}x${Math.round(box.height)}`
    }),
  )
}

for (const [label, viewport] of [
  ['desktop', DESKTOP],
  ['375 wide', PHONE],
] as const) {
  test(`the job indicator appearing moves nothing at ${label}`, async ({ page }) => {
    await signedInWatched(page, viewport)
    let busy = false
    await page.route(ACTIVE_JOBS_PAGE, async (route) => {
      const response = await route.fetch()
      const body = (await response.json()) as Record<string, unknown>
      await route.fulfill({ response, json: busy ? oneJobRunning(body) : idleJobs(body) })
    })
    await jobEventsEvery(page, EVENTS_EVERY_MS)
    const made = await theMade(page)
    await page.goto(made.run)
    await expect(page.getByRole('button', { name: 'Share' })).toBeVisible()
    await settle(page)
    const before = await headerActions(page)
    await forget(page)
    busy = true
    await expect(page.getByRole('link', { name: '1 running' })).toBeVisible({ timeout: 20_000 })
    const visit = await measured(page, `${label} job indicator appears`)
    report(visit)
    expect.soft(visit.shift, `layout shift as the indicator appears at ${label}`).toBe(0)
    expect(await headerActions(page), 'the header actions keep their place').toEqual(before)
  })
}

function asRead(body: Record<string, unknown>) {
  return body
}

async function readAgain(page: Page) {
  await page.waitForTimeout(READ_FRESH_MS + FRESH_MARGIN_MS)
  await page.evaluate(() => window.dispatchEvent(new Event('visibilitychange')))
}

test('a failed re-read keeps the shown data, with a one-line notice', async ({ page }) => {
  test.setTimeout(240_000)
  await signedInWatched(page)
  const made = await theMade(page)
  const title = page.getByRole('heading', { level: 1 })
  const places = [
    ['run', made.run, new RegExp(`/api/v1${made.run}$`), running, null, title],
    ['sweep', made.sweep, new RegExp(`/api/v1${made.sweep}$`), running, null, title],
    ['analysis', made.analysis, new RegExp(`/api/v1${made.analysis}$`), running, null, title],
    ['list of runs', '/runs', /\/api\/v1\/runs\?limit=500$/, asRead, null, page.getByRole('table', { name: 'Runs' })],
    ['breakdown', made.run, /\/breakdown\?adjustment=[^&]+&by=dte&count=positions$/, asRead, 'When it works', page.getByRole('table', { name: 'Days to expiry' })],
  ] as const
  for (const [what, path, polled, edit, tab, shownBy] of places) {
    const held = await holdActive(page, polled, edit)
    await page.goto(path)
    await expect(title).not.toHaveText(/^Reading/)
    if (tab !== null) {
      await page.getByRole('tab', { name: tab }).click()
    }
    await expect(shownBy).toBeVisible()
    await settle(page)
    const shown = (await shownBy.textContent()) ?? ''
    const rows = await shownBy.getAttribute('aria-rowcount')
    held.failing(true)
    if (edit === asRead) {
      await readAgain(page)
    }
    const notice = page.getByRole('status').filter({ hasText: /could not be read again/ })
    await expect(notice, `the ${what}'s notice`).toBeVisible({ timeout: 30_000 })
    await expect(notice).toContainText('the service is unavailable')
    if (rows !== null) {
      await expect(shownBy, `the ${what} keeps every row`).toHaveAttribute('aria-rowcount', rows)
    }
    const stillShown = async () => {
      const now = (await shownBy.textContent()) ?? ''
      return now !== '' && shown.startsWith(now)
    }
    await expect.poll(stillShown, { message: `the ${what} still shown, its rows in order, the notice taking a line` }).toBe(true)
    await expect(page.getByRole('alert'), `no error in place of the ${what}`).toHaveCount(0)
    console.log(`steady a failed re-read of the ${what}: "${await notice.textContent()}"`)
    held.failing(false)
    if (edit === asRead) {
      await readAgain(page)
    }
    await expect(notice, `the ${what}'s notice goes once a read succeeds`).toHaveCount(0, { timeout: 30_000 })
    await page.unroute(polled)
  }
})
