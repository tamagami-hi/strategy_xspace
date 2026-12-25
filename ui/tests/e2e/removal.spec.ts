import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, csrfOf, fromTheMenu, roomForJobs, signedInAsAdmin, RUN_JOBS, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const ANALYSED = 'the straddle whose analysis goes'
const LISTED = 'the straddle removed from the list'
const WHOLE = 'the straddle removed with its results'
const SPENT = 'the straddle with a spent hold-out'
const HELD_OUT = { from_date: '2026-10-27', to_date: '2026-10-28' }
const FINISHED_WITHIN_MS = 60_000
const ENDED = ['done', 'failed']
const AUTOMATIC = ['margin', 'attribution']

interface Run {
  id: string
  name: string
  status: string
  strategy: { id: string }
  analyses: { analysis_id: string; kind: string; status: string }[]
}

async function runOf(page: Page, id: string) {
  return (await (await patiently(() => page.request.get(`/api/v1/runs/${id}`))).json()) as Run
}

async function analysed(page: Page, id: string) {
  const settled = async () => {
    const { status, analyses } = await runOf(page, id)
    return status === 'done' && analyses.length > 0 && analyses.every((each) => ENDED.includes(each.status))
  }
  await expect.poll(settled, { timeout: FINISHED_WITHIN_MS, intervals: [1_000] }).toBe(true)
  return runOf(page, id)
}

async function ran(page: Page, strategy: string) {
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await roomForJobs(page, RUN_JOBS)
  await buildAndRun(page, strategy)
  return analysed(page, new URL(page.url()).pathname.split('/')[2])
}

async function ask(page: Page, name: string) {
  const remove = page.getByRole('button', { name, exact: true })
  await expect(remove).toBeInViewport({ ratio: 1 })
  await remove.click()
  const dialog = page.getByRole('alertdialog')
  await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused()
  await expect(dialog.getByText('This cannot be undone.')).toBeVisible()
  return dialog
}

async function searchFinds(page: Page, words: string) {
  await page.keyboard.press('Control+k')
  const dialog = page.getByRole('dialog', { name: 'Search' })
  await dialog.getByRole('combobox', { name: 'Search pages and results' }).fill(words)
  await expect(dialog.getByText('Reading runs, sweeps, strategies and analyses…')).toHaveCount(0)
  return dialog.getByRole('option')
}

test('an analysis is removed from its page, its run then has none, and its address says it is gone', async ({ page }) => {
  test.setTimeout(180_000)
  const run = await ran(page, ANALYSED)
  const [{ analysis_id: analysis }] = run.analyses.filter((each) => each.kind === 'full')
  for (const { analysis_id: automatic } of run.analyses.filter((each) => AUTOMATIC.includes(each.kind))) {
    const removed = await patiently(async () => page.request.delete(`/api/v1/analyses/${automatic}`, { headers: { 'X-SSP-CSRF': await csrfOf(page) } }))
    expect(removed.status(), 'the margin and the attribution worked out by themselves go first, leaving the full suite alone').toBe(204)
  }
  await page.goto(`/analyses/${analysis}`)
  const question = `Remove the analysis “The full suite” of ${run.name}?`
  const asked = await ask(page, 'Remove this analysis')
  await expect(asked.getByRole('heading', { name: question })).toBeVisible()
  await expect(asked.getByText('Its report, figures and tables go with it. The run and its results stay.')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(asked).toHaveCount(0)
  await expect(page).toHaveURL(new RegExp(`/analyses/${analysis}$`))

  await (await ask(page, 'Remove this analysis')).getByRole('button', { name: 'Remove the analysis' }).click()
  await expect(page).toHaveURL(/\/analyses$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Analyses' })).toBeVisible()
  await expect(page.getByText('Reading the analyses…')).toHaveCount(0)
  await expect(page.getByRole('row').filter({ hasText: run.name })).toHaveCount(0)

  await page.goto(`/runs/${run.id}`)
  await expect(page.getByRole('group', { name: 'Net profit' })).toBeVisible()
  await page.getByRole('tab', { name: 'All figures' }).click()
  await expect(page.getByRole('region', { name: 'Analyses' }).getByText('This view has no analysis.')).toBeVisible()

  await page.goto(`/analyses/${analysis}`)
  await expect(page.getByRole('heading', { level: 1, name: 'This analysis is not here' })).toBeVisible()
  await page.getByRole('main').getByRole('link', { name: 'All analyses' }).click()
  await expect(page).toHaveURL(/\/analyses$/)
})

test('a run is removed from the run list, which stays, and search and its address no longer find it', async ({ page }) => {
  test.setTimeout(180_000)
  const run = await ran(page, LISTED)
  await fromTheMenu(page, 'Runs')
  const row = page.getByRole('table', { name: 'Runs' }).getByRole('link', { name: run.name, exact: true })
  await expect(row).toBeVisible()
  const asked = await ask(page, `Remove ${run.name}`)
  await expect(asked.getByRole('heading', { name: `Remove the run “${run.name}”?` })).toBeVisible()
  await asked.getByRole('button', { name: 'Remove the run' }).click()
  await expect(page.getByRole('alertdialog')).toHaveCount(0)
  await expect(page).toHaveURL(/\/runs$/)
  await expect(row).toHaveCount(0)
  await expect(await searchFinds(page, `${LISTED},`)).toHaveCount(0)
  await page.keyboard.press('Escape')
  await page.goto(`/runs/${run.id}`)
  await expect(page.getByRole('heading', { level: 1, name: 'This run is not here' })).toBeVisible()
})

test('a strategy is removed with its results: it, its run and its analysis leave every list', async ({ page }) => {
  test.setTimeout(180_000)
  const run = await ran(page, WHOLE)
  await fromTheMenu(page, 'Strategies')
  await expect(page.getByRole('link', { name: WHOLE, exact: true })).toBeVisible()
  await page.getByRole('link', { name: WHOLE, exact: true }).scrollIntoViewIfNeeded()
  const asked = await ask(page, `Remove ${WHOLE}`)
  await expect(asked.getByRole('heading', { name: `Remove the strategy “${WHOLE}” and its results?` })).toBeVisible()
  await expect(asked.getByText('It has 1 version and 1 run.')).toBeVisible()
  await expect(asked.getByRole('radio', { name: 'The strategy alone' })).toBeDisabled()
  await expect(asked.getByText('1 run cites it, so it cannot go alone.')).toBeVisible()
  await asked.getByRole('button', { name: 'Remove the strategy and its results' }).click()
  await expect(page.getByRole('alertdialog')).toHaveCount(0)
  await expect(page).toHaveURL(/\/strategies$/)
  await expect(page.getByRole('link', { name: WHOLE, exact: true })).toHaveCount(0)
  await page.getByRole('checkbox', { name: 'Show archived' }).check()
  await expect(page.getByRole('link', { name: new RegExp(WHOLE) })).toHaveCount(0)
  await expect(await searchFinds(page, WHOLE)).toHaveCount(0)
  await page.keyboard.press('Escape')
  for (const [path, what] of [
    [`/runs/${run.id}`, 'run'],
    [`/analyses/${run.analyses[0].analysis_id}`, 'analysis'],
    [`/strategies/${run.strategy.id}`, 'strategy'],
  ]) {
    await page.goto(path)
    await expect(page.getByRole('heading', { level: 1, name: `This ${what} is not here` }), path).toBeVisible()
  }
  await fromTheMenu(page, 'Home')
  await expect(page.getByRole('heading', { level: 1, name: 'Home' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Activity' })).toBeVisible()
  await expect(page.getByRole('link', { name: new RegExp(WHOLE) })).toHaveCount(0)
})

test('a refusal is shown as the server sends it: a spent hold-out keeps its run, so its strategy stays', async ({ page }) => {
  test.setTimeout(240_000)
  const { strategy } = await ran(page, SPENT)
  const headers = { 'X-SSP-CSRF': await csrfOf(page) }
  const locked = await patiently(() => page.request.post(`/api/v1/strategies/${strategy.id}/holdout`, { headers, data: HELD_OUT }))
  expect(locked.status()).toBe(201)
  const { holdout_id: holdout } = (await locked.json()) as { holdout_id: string }
  await roomForJobs(page, RUN_JOBS)
  const spent = await patiently(() => page.request.post(`/api/v1/holdouts/${holdout}/spend`, {
    headers,
    data: {
      strategy_version: 1,
      name: 'the last look',
      data_mode: 'per_second',
      bar_timeframe: null,
      fill_model: 'next_touch',
      capital_paise: null,
      brokerage_plan_id: null,
      include_untrusted_days: false,
    },
  }))
  expect(spent.status()).toBe(202)
  await analysed(page, ((await spent.json()) as { run_id: string }).run_id)

  await page.goto(`/strategies/${strategy.id}`)
  const asked = await ask(page, 'Remove this strategy')
  await asked.getByRole('button', { name: 'Remove the strategy', exact: true }).click()
  const alert = asked.getByRole('alert')
  await expect(alert).toHaveText('a run, sweep, trial or hold-out cites this strategy: archive it instead')
  await asked.getByRole('radio', { name: 'The strategy and its results' }).check()
  await expect(alert).toHaveCount(0)
  await asked.getByRole('button', { name: 'Remove the strategy and its results' }).click()
  await expect(alert).toContainText('the run "the last look" stays: this run is its strategy\'s hold-out spend')
  await expect(alert.getByRole('listitem')).toHaveText("run the last look: this run is its strategy's hold-out spend")
  await expect(alert.getByText(/^Nothing was removed\. A hold-out is spent once and its run stays for good/)).toBeVisible()
  await asked.getByRole('button', { name: 'Cancel' }).click()
  await expect(page).toHaveURL(new RegExp(`/strategies/${strategy.id}$`))
  await expect(page.getByRole('heading', { level: 1, name: SPENT })).toBeVisible()
  await fromTheMenu(page, 'Strategies')
  await expect(page.getByRole('link', { name: SPENT, exact: true })).toBeVisible()
})
