import { type APIResponse, type Browser, type Locator, type Page, type Response, expect, test } from '@playwright/test'

export const ADMIN = { username: 'e2e-admin', password: 'the end-to-end admin password' }
const port = Number(process.env.SSP_E2E_PORT ?? 31450)
export const SECOND_ORIGIN = `http://127.0.0.1:${port + 1}`
export const LOT_MASTER_ORIGIN = `http://127.0.0.1:${port + 2}`

const TOO_MANY = 429
const PATIENT_TRIES = 20
const SECOND_MS = 1000

export async function patiently(send: () => Promise<APIResponse>): Promise<APIResponse> {
  let answer = await send()
  for (let tries = 1; answer.status() === TOO_MANY && tries < PATIENT_TRIES; tries += 1) {
    const wait = Number(answer.headers()['retry-after'] ?? 1) * SECOND_MS
    await new Promise((done) => setTimeout(done, wait))
    answer = await send()
  }
  return answer
}

const TEST_RATE = {
  effective_from: '2026-01-01',
  rate_pct: '5.25',
  note: 'a test value of the end-to-end run, not an RBI repo rate',
}

export interface RunSetup {
  from?: string
  to?: string
  capital?: string
  benchmark?: string
  plan?: string
  slippage?: string
  special?: 'include' | 'leave_out'
}

export function menu(page: Page) {
  return page.getByRole('navigation', { name: 'Pages' })
}

export async function fromTheMenu(page: Page, name: string) {
  const listed = menu(page).getByRole('link', { name, exact: true })
  const opener = page.getByRole('button', { name: 'Open the menu' })
  await expect(listed.or(opener).filter({ visible: true })).toHaveCount(1)
  if (!(await listed.isVisible())) {
    await opener.click()
  }
  await listed.click()
}

export async function signIn(page: Page, who: { username: string; password: string } = ADMIN) {
  await page.goto('/')
  await expect(page).toHaveURL(/\/login$/)
  await page.getByLabel('Username').fill(who.username)
  await page.getByLabel('Password').fill(who.password)
  await page.getByRole('button', { name: 'Sign in' }).click()
}

export async function savedStraddle(page: Page, name: string, underlying = 'NIFTY') {
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: underlying, exact: true })).toBeEnabled()
  await page.getByRole('radio', { name: underlying, exact: true }).check()
  await page.getByLabel('Name', { exact: true }).fill(name)
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${name}, version 1` })).toBeVisible()
}

export async function signedInAsAdmin(page: Page) {
  await signIn(page)
  await expect(page.getByRole('button', { name: `Account: ${ADMIN.username}` })).toBeVisible()
}

export async function signOut(page: Page, username: string) {
  await page.getByRole('button', { name: `Account: ${username}` }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
}

export async function csrfOf(page: Page) {
  return (await (await patiently(() => page.request.get('/api/v1/auth/me'))).json()).csrf_token as string
}

export async function closeTheSessionToday(page: Page) {
  const status = await (await patiently(() => page.request.get('/api/v1/market/status'))).json()
  if (!status.session_open) {
    return
  }
  const csrf = await csrfOf(page)
  const today = new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata' }).format(new Date())
  for (const exchange of ['NSE', 'BSE']) {
    const added = await patiently(() => page.request.post('/api/v1/admin/holidays', {
      headers: { 'X-SSP-CSRF': csrf },
      data: { date: today, exchange, description: 'the end-to-end run', source: 'e2e' },
    }))
    expect(added.status()).toBe(201)
  }
}

export async function enterTheTestRate(page: Page) {
  const entered = await patiently(async () => page.request.post('/api/v1/admin/risk-free-rates', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: TEST_RATE,
  }))
  expect(entered.status()).toBe(201)
}

export async function lotMasterAnswers(page: Page, status: number) {
  const told = await patiently(() => page.request.put(`${LOT_MASTER_ORIGIN}/${status}`))
  expect(told.ok()).toBe(true)
}

export async function tile(page: Page, name: string) {
  return (await page.getByRole('group', { name }).locator('strong').textContent()) ?? ''
}

export async function secondPage(browser: Browser) {
  const context = await browser.newContext({ baseURL: SECOND_ORIGIN })
  return context.newPage()
}

export async function declareParameter(page: Page, number: number, name: string, value: string, values: string) {
  await page.getByRole('button', { name: 'Add a parameter' }).click()
  const parameter = page.getByRole('group', { name: `Parameter ${number}` })
  await parameter.getByLabel('Parameter name').fill(name)
  await parameter.getByLabel('Value', { exact: true }).fill(value)
  await parameter.getByRole('combobox', { name: 'Sweep' }).selectOption('values')
  await parameter.getByLabel('Sweep values').fill(values)
}

export async function startTheRun(page: Page, { from, to, capital, benchmark, plan, special }: RunSetup = {}) {
  await expect(page.getByRole('heading', { name: /^Run .*, version \d+$/ })).toBeVisible()
  if (from !== undefined) {
    await page.getByLabel('From', { exact: true }).fill(from)
  }
  if (to !== undefined) {
    await page.getByLabel('To', { exact: true }).fill(to)
  }
  if (capital !== undefined) {
    await page.getByLabel('Capital, ₹').fill(capital)
  }
  if (benchmark !== undefined) {
    await page.getByLabel('Benchmark Sharpe, annualised').fill(benchmark)
  }
  if (plan !== undefined) {
    await page.getByRole('combobox', { name: 'Brokerage plan' }).selectOption({ label: plan })
  }
  if (special !== undefined) {
    await page.getByRole('combobox', { name: 'Special sessions' }).selectOption(special)
  }
  await roomForJobs(page, RUN_JOBS)
  const started = startedJob(page, 'runs')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const newest = await rowOfStarted(page, started)
  await expect(newest).toContainText('done', { timeout: 60_000 })
  await newest.getByRole('link').first().click()
  await expect(page.getByText("The base view: the strategy's own filters and slippage percentage")).toBeVisible()
}

const ANALYSED_WITHIN_MS = 90_000
const LAST_OF_THE_FULL_ANALYSIS = /^Net profit at 2% slippage/
export const RUN_JOBS = 4
export const ONE_JOB = 1

const START_PATHS = { runs: '/api/v1/runs', sweeps: '/api/v1/sweeps', 'walk-forward': '/api/v1/sweeps/walk-forward' }

export function startedJob(page: Page, kind: keyof typeof START_PATHS): Promise<Response> {
  return page.waitForResponse(
    (response) => response.request().method() === 'POST' && new URL(response.url()).pathname === START_PATHS[kind],
  )
}

export async function rowOfStarted(page: Page, started: Promise<Response>): Promise<Locator> {
  const answer = await (await started).json()
  const link = answer.run_id ? `/runs/${answer.run_id}` : `/sweeps/${answer.sweep_id}`
  expect(answer.run_id ?? answer.sweep_id, 'the job the Start button made').toBeTruthy()
  return page.getByRole('row').filter({ has: page.locator(`a[href$="${link}"]`) })
}

export async function cellsOf(table: Locator, name: string) {
  const row = table.getByRole('row').filter({ has: table.page().getByRole('cell', { name, exact: true }) })
  await expect(row).toBeVisible()
  return row.getByRole('cell').allTextContents()
}

export const TRADES_PARTS = ['Days', 'Paths and exits', 'Events', 'Trades'] as const
export type TradesPart = (typeof TRADES_PARTS)[number]

export async function choosePart(page: Page, part: TradesPart) {
  const choice = page.getByRole('group', { name: 'What to list' }).getByRole('button', { name: part, exact: true })
  await choice.click()
  await expect(choice).toHaveAttribute('aria-pressed', 'true')
}

export async function openPart(page: Page, part: TradesPart) {
  await page.getByRole('tab', { name: 'Trades', exact: true }).click()
  await choosePart(page, part)
}

export async function analysedInFull(page: Page) {
  await page.getByRole('tab', { name: 'All figures' }).click()
  const figures = page.getByRole('table', { name: 'Every figure' })
  await expect(figures.getByRole('row', { name: LAST_OF_THE_FULL_ANALYSIS })).toBeVisible({ timeout: ANALYSED_WITHIN_MS })
  return figures
}

export async function askFor(page: Page, kind: string, section: string) {
  await page.getByRole('tab', { name: 'All figures' }).click()
  const analysis = page.getByRole('region', { name: 'Analyses' })
  await analysis.getByRole('button', { name: 'Another analysis' }).click()
  const asked = page.getByRole('dialog', { name: 'Another analysis' })
  await asked.getByLabel('Kind').selectOption(kind)
  await roomForJobs(page, ONE_JOB)
  await asked.getByRole('button', { name: 'Request the analysis' }).click()
  await expect(asked.getByText(/^analysis requested/)).toBeVisible()
  await asked.getByRole('button', { name: 'Close' }).click()
  return shownAnalysis(page, kind, section)
}

export async function shownAnalysis(page: Page, kind: string, section: string) {
  await page.getByRole('tab', { name: 'All figures' }).click()
  const analysis = page.getByRole('region', { name: 'Analyses' })
  const listed = analysis.getByRole('combobox', { name: 'Analysis', exact: true })
  const row = listed.getByRole('option', { name: new RegExp(`^${kind},`) })
  await expect(row).toBeAttached()
  const id = (await row.getAttribute('value')) ?? ''
  await listed.selectOption(id)
  const numbers = analysis.getByRole('table', { name: `${section} in numbers`, exact: true })
  await expect(numbers).toBeVisible({ timeout: ANALYSED_WITHIN_MS })
  await expect(analysis.getByRole('alert')).toHaveCount(0)
  return { analysis, numbers, id }
}

export async function buildAndRun(page: Page, name: string, setup: RunSetup = {}) {
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(name)
  await page.getByLabel('Slippage, % of premium').fill(setup.slippage ?? '0.5')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${name}, version 1` })).toBeVisible()
  await startTheRun(page, setup)
}

const JOBS_A_MINUTE = 30
const MINUTE_MS = 60_000
const ROOM_WAIT_MS = 75_000

interface ListedJob {
  created_ts: number
  target: { analysis_id?: string }
}

export const ACTIVE_JOBS = '/api/v1/jobs?status=queued,claimed,running&order=newest&limit=500'
const NEWEST_JOBS = '/api/v1/jobs?order=newest&limit=100'

async function listedJobs(page: Page, path: string) {
  return ((await (await patiently(() => page.request.get(path))).json()) as { items: ListedJob[] }).items
}

async function outsideItsOwnTime(wait: () => Promise<void>, atMost: number) {
  const own = test.info().timeout
  if (own === 0) {
    return wait()
  }
  const began = Date.now()
  test.setTimeout(own + atMost)
  await wait()
  test.setTimeout(own + Date.now() - began)
}

export async function roomForJobs(page: Page, needed: number) {
  const roomTaken = async () => {
    const [active, newest] = [await listedJobs(page, ACTIVE_JOBS), await listedJobs(page, NEWEST_JOBS)]
    const analyses = (await (await patiently(() => page.request.get('/api/v1/analyses?limit=500'))).json()) as {
      items: { id: string; status: string }[]
    }
    const queued = new Set(active.map((job) => job.target.analysis_id))
    const deferred = analyses.items.filter((each) => each.status === 'queued' && !queued.has(each.id))
    const created = newest.filter((job) => Date.now() - job.created_ts < MINUTE_MS).length
    return deferred.length === 0 ? created : Number.POSITIVE_INFINITY
  }
  const room = () =>
    expect
      .poll(roomTaken, { timeout: ROOM_WAIT_MS, intervals: [1_000], message: 'no follow-up waits for room, and the room is there' })
      .toBeLessThanOrEqual(JOBS_A_MINUTE - needed)
  await outsideItsOwnTime(room, ROOM_WAIT_MS + SECOND_MS)
}

export function tokenRadius(page: Page, name: string) {
  return page.evaluate((variable) => {
    const probe = document.createElement('span')
    probe.style.borderTopLeftRadius = `var(${variable})`
    document.body.append(probe)
    const radius = getComputedStyle(probe).borderTopLeftRadius
    probe.remove()
    return radius
  }, name)
}
