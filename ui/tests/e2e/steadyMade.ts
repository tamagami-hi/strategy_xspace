import { type Page, test as base, expect } from '@playwright/test'
import { closeTheSessionToday, declareParameter, fromTheMenu, roomForJobs, signedInAsAdmin, startTheRun } from './support'
import { DESKTOP, forget, slowAnswers, watchFrames } from './steadiness'

export const NAME = 'the steady straddle'
const STEADY_JOBS = 10
const MADE_WITHIN_MS = 240_000
const SWEEP_DONE_WITHIN_MS = 120_000
const FINISHED_WITHIN_MS = 60_000
const FINISHED = ['done', 'failed', 'cancelled']

export interface Made {
  run: string
  strategy: string
  version: string
  sweep: string
  analysis: string
}

export function idOf(path: string) {
  return path.split('/').at(-1) ?? ''
}

const BUSY = 429
const BUSY_TRIES = 20
const BUSY_WAIT_MS = 1_500

async function read<T>(page: Page, path: string): Promise<T> {
  let answered = await page.request.get(path)
  for (let tries = 1; answered.status() === BUSY && tries < BUSY_TRIES; tries += 1) {
    await page.waitForTimeout(BUSY_WAIT_MS)
    answered = await page.request.get(path)
  }
  expect(answered.ok(), `${path} answered ${answered.status()}`).toBe(true)
  return (await answered.json()) as T
}

export async function theMade(page: Page): Promise<Made> {
  const strategies = await read<{ items: { id: string; name: string }[] }>(page, '/api/v1/strategies?limit=500')
  const strategy = strategies.items.find((each) => each.name === NAME)?.id ?? ''
  const runs = await read<{ items: { id: string; strategy: { id: string } }[] }>(page, '/api/v1/runs?limit=500')
  const run = runs.items.find((each) => each.strategy.id === strategy)?.id ?? ''
  const sweeps = await read<{ items: { id: string }[] }>(page, `/api/v1/sweeps?strategy_id=${strategy}&limit=1`)
  const detail = await read<{ analyses: { analysis_id: string }[] }>(page, `/api/v1/runs/${run}`)
  expect(strategy, 'the steady straddle').not.toBe('')
  return {
    run: `/runs/${run}`,
    strategy,
    version: '1',
    sweep: `/sweeps/${sweeps.items[0]?.id ?? ''}`,
    analysis: `/analyses/${detail.analyses[0]?.analysis_id ?? ''}`,
  }
}

async function isMade(page: Page) {
  const strategies = await read<{ items: { name: string }[] }>(page, '/api/v1/strategies?limit=500')
  return strategies.items.some((each) => each.name === NAME)
}

async function make(page: Page) {
  await closeTheSessionToday(page)
  await roomForJobs(page, STEADY_JOBS)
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
  await expect(page.getByLabel('Trial count')).toHaveText('2 trials')
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  await page.goto(`${setup.pathname}${setup.search}`)
  await startTheRun(page)
  await page.getByRole('button', { name: 'Adjust' }).click()
  const adjust = page.getByRole('dialog', { name: 'Adjust the result' })
  await adjust.getByLabel('Slippage %', { exact: true }).fill('1.5')
  await adjust.getByRole('button', { name: 'Apply' }).click()
  await expect(page.getByText(/^An adjustment: slippage 1\.5%/)).toBeVisible()
  await page.goto('/jobs')
  await expect(page.getByRole('row', { name: /^Sweep / }).first()).toContainText('done', { timeout: SWEEP_DONE_WITHIN_MS })
}

async function statusesOf(page: Page, made: Made) {
  const run = await read<{ analyses: { status: string }[] }>(page, `/api/v1${made.run}`)
  const sweep = await read<{ status: string; analysis_id: string | null }>(page, `/api/v1${made.sweep}`)
  const sweepAnalysis = sweep.analysis_id === null ? [] : [await read<{ status: string }>(page, `/api/v1/analyses/${sweep.analysis_id}`)]
  return [...run.analyses, sweep, ...sweepAnalysis].map((each) => each.status)
}

async function finished(page: Page, made: Made) {
  await expect
    .poll(async () => (await statusesOf(page, made)).filter((status) => !FINISHED.includes(status)), {
      timeout: FINISHED_WITHIN_MS,
      message: `the jobs of ${NAME} finish`,
    })
    .toEqual([])
}

export const test = base.extend<{}, { made: Made }>({
  made: [
    async ({ browser }, use, workerInfo) => {
      const context = await browser.newContext({ baseURL: workerInfo.project.use.baseURL })
      const page = await context.newPage()
      await signedInAsAdmin(page)
      if (!(await isMade(page))) {
        await make(page)
      }
      const made = await theMade(page)
      await finished(page, made)
      await context.close()
      await use(made)
    },
    { scope: 'worker', auto: true, timeout: MADE_WITHIN_MS },
  ],
})

export function running(body: Record<string, unknown>) {
  return { ...body, status: 'running', finished_ts: null }
}

export function aJobRunning(body: Record<string, unknown>) {
  const items = body.items as Record<string, unknown>[]
  return { ...body, items: items.map((job, at) => (at === 0 ? { ...running(job), started_ts: job.created_ts } : job)) }
}

export const ACTIVE_JOBS_PAGE = /\/api\/v1\/jobs\?status=queued,claimed,running&order=newest&limit=100$/

const HELD_AT = Date.now()
const A_RUNNING_JOB = {
  job_id: 'the-steady-job',
  kind: 'builder_run',
  target: {},
  status: 'running',
  progress: null,
  reason: null,
  starts_after_ts: null,
  error: null,
  created_ts: HELD_AT,
  started_ts: HELD_AT,
  finished_ts: null,
  analysis: null,
}

export function oneJobRunning(body: Record<string, unknown>) {
  const items = body.items as Record<string, unknown>[]
  return items.length > 0 ? aJobRunning(body) : { ...body, items: [A_RUNNING_JOB], total: 1 }
}

const API = /\/api\/v1\/(?!jobs\/stream)/

export async function signedInWatched(page: Page, viewport = DESKTOP, slow = false) {
  await page.setViewportSize(viewport)
  await watchFrames(page)
  await signedInAsAdmin(page)
  if (slow) {
    await slowAnswers(page, API)
  }
}

export async function menuLinks(page: Page, phone: boolean) {
  const nav = phone
    ? page.getByRole('dialog', { name: 'Menu' }).getByRole('navigation', { name: 'Pages' })
    : page.getByRole('navigation', { name: 'Pages' })
  if (phone) {
    await page.getByRole('button', { name: 'Open the menu' }).click()
  }
  const links = await nav.getByRole('link').evaluateAll((found) =>
    found.map((link) => ({ name: (link.textContent ?? '').trim(), href: link.getAttribute('href') ?? '' })),
  )
  if (phone) {
    await page.keyboard.press('Escape')
  }
  return links
}

export async function throughTheMenu(page: Page, name: string, phone: boolean) {
  if (phone) {
    await page.getByRole('button', { name: 'Open the menu' }).click()
    await expect(page.getByRole('dialog', { name: 'Menu' })).toBeVisible()
  }
  await forget(page)
  await page.getByRole('navigation', { name: 'Pages' }).getByRole('link', { name, exact: true }).click()
}
