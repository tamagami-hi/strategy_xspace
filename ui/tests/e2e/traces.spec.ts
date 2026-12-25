import { type Page, expect, test } from '@playwright/test'
import { ACTIVE_JOBS, RUN_JOBS, type TradesPart, fromTheMenu, openPart, closeTheSessionToday, declareParameter, roomForJobs, signedInAsAdmin, startTheRun, patiently } from './support'

const NAME = 'the traced straddle'
const DRAWN_WITHIN_MS = 120_000
const SETTLED_WITHIN_MS = 240_000
const PBO_SCATTER = 'pbo_scatter'
const PBO_FIGURE = {
  data: [{ type: 'scattergl', mode: 'markers', x: [0.4, 0.1, -0.2], y: [0.1, -0.3, 0.2], marker: { size: 5, opacity: 0.3 } }],
  layout: {
    title: { text: 'The chosen trial in and out of sample, each combination' },
    xaxis: { title: { text: 'daily Sharpe ratio, in sample' } },
    yaxis: { title: { text: 'daily Sharpe ratio, out of sample' } },
  },
}
const UNFINISHED = ['queued', 'claimed', 'running']

interface Traced {
  type: string
  where: 'run' | 'sweep'
  tab: string
  part?: TradesPart
  chart: string
  served?: boolean
}

const TRACES: Traced[] = [
  { type: 'scatter', where: 'run', tab: 'Trades', part: 'Paths and exits', chart: 'How far each trade went against you and for you' },
  { type: 'bar', where: 'run', tab: 'When it works', chart: 'By days to expiry, the average trade' },
  { type: 'histogram', where: 'run', tab: 'Risk and confidence', chart: 'Return histogram' },
  { type: 'heatmap', where: 'run', tab: 'Trades', part: 'Days', chart: 'Calendar of daily P&L' },
  { type: 'waterfall', where: 'run', tab: 'Costs and margin', chart: 'From before costs to the net profit' },
  { type: 'scattergl', where: 'sweep', tab: 'Analysis', chart: 'The chosen trial in and out of sample', served: true },
]

async function read<T>(page: Page, path: string): Promise<T> {
  const answered = await patiently(() => page.request.get(path))
  expect(answered.ok(), path).toBe(true)
  return (await answered.json()) as T
}

async function placeOf(page: Page, where: Traced['where']) {
  const strategies = await read<{ items: { id: string; name: string }[] }>(page, '/api/v1/strategies?limit=500')
  const strategy = strategies.items.find((each) => each.name === NAME)?.id ?? ''
  expect(strategy, NAME).not.toBe('')
  if (where === 'sweep') {
    const sweeps = await read<{ items: { id: string }[] }>(page, `/api/v1/sweeps?strategy_id=${strategy}&limit=1`)
    return `/sweeps/${sweeps.items[0]?.id ?? ''}`
  }
  const runs = await read<{ items: { id: string; strategy: { id: string } }[] }>(page, '/api/v1/runs?limit=500')
  for (const { id } of runs.items.filter((each) => each.strategy.id === strategy)) {
    const detail = await read<{ analyses: unknown[] }>(page, `/api/v1/runs/${id}`)
    if (detail.analyses.length > 0) {
      return `/runs/${id}`
    }
  }
  throw new Error('the traced run, the one analysed, is not listed')
}

async function jobsUnfinished(page: Page) {
  const jobs = await read<{ items: { status: string }[] }>(page, ACTIVE_JOBS)
  return jobs.items.filter((job) => UNFINISHED.includes(job.status)).length
}

async function servedPbo(page: Page) {
  await page.route(/\/api\/v1\/analyses\/[^/]+$/, async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { figures: string[] }
    await route.fulfill({ response, json: { ...body, figures: [...body.figures, PBO_SCATTER] } })
  })
  await page.route(new RegExp(`/api/v1/analyses/[^/]+/figures/${PBO_SCATTER}$`), (route) => route.fulfill({ json: PBO_FIGURE }))
}

async function drawnTraces(page: Page, chart: string) {
  const plot = page.getByRole('img', { name: chart, exact: true }).first()
  await expect(plot, chart).toHaveClass(/js-plotly-plot/, { timeout: DRAWN_WITHIN_MS })
  return plot.evaluate((node) => {
    const drawn = node as unknown as { data: { type?: string }[]; _fullData: { type: string; visible: unknown }[] }
    return {
      asked: drawn.data.map((trace) => trace.type ?? 'scatter'),
      drawn: drawn._fullData.map((trace) => trace.type),
      hidden: drawn._fullData.filter((trace) => trace.visible === false).length,
      surfaces: node.querySelectorAll('.main-svg, canvas').length,
    }
  })
}

test('a run and a sweep whose charts hold every trace type in use', async ({ page }) => {
  test.setTimeout(300_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(NAME)
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await declareParameter(page, 1, 'sl_pct', '25', '20 30')
  const leg = page.getByRole('group', { name: 'Leg 1' })
  await leg.getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await leg.getByRole('combobox', { name: 'Stop-loss value: set to' }).selectOption('sl_pct')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${NAME}, version 1` })).toBeVisible()
  const setup = new URL(page.url())
  await page.getByRole('link', { name: 'Sweep this version instead' }).click()
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await roomForJobs(page, RUN_JOBS)
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  await page.goto(`${setup.pathname}${setup.search}`)
  await startTheRun(page)
  await expect
    .poll(() => jobsUnfinished(page), { timeout: SETTLED_WITHIN_MS, message: 'the sweep, the run and their analyses done' })
    .toBe(0)
})

for (const { type, where, tab, part, chart, served } of TRACES) {
  test(`a ${type} trace draws as a ${type}: ${chart}`, async ({ page }) => {
    test.setTimeout(180_000)
    await signedInAsAdmin(page)
    if (served) {
      await servedPbo(page)
    }
    await page.goto(await placeOf(page, where))
    if (part === undefined) {
      await page.getByRole('tab', { name: tab, exact: true }).click()
    } else {
      await openPart(page, part)
    }
    const traced = await drawnTraces(page, chart)
    console.log(`traces ${chart}: asked ${traced.asked.join(',')}, drawn ${traced.drawn.join(',')}`)
    expect(traced.asked, `${chart} asks for a ${type}`).toContain(type)
    expect(traced.drawn, `${chart} drawn with the trace types it asked for`).toEqual(traced.asked)
    expect(traced.hidden, `no trace of ${chart} left hidden`).toBe(0)
    expect(traced.surfaces, `${chart} has a surface drawn`).toBeGreaterThan(0)
    await expect(page.getByRole('alert')).toHaveCount(0)
  })
}
