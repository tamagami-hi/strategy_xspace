import { type Page, expect, test } from '@playwright/test'
import { fromTheMenu, buildAndRun, declareParameter, signedInAsAdmin, rowOfStarted, startedJob, roomForJobs, RUN_JOBS, ONE_JOB, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const DAY_WITH_A_BAR_CLOSING_AT_09_20 = '2026-10-26'
let runPath = ''

const SOME_FILLS = /[1-9][\d,]* fills? · excl\. brokerage/
const NOT_ZERO_RUPEES = /^₹[\d,.]*[1-9]/
const PHONE = { width: 375, height: 812 }
const SWEEP_TABS = ['Summary', 'Walk-forward', 'Is it real', 'Heatmap', 'Analysis']

const FIGURES = [
  'Deflated Sharpe ratio',
  'Minimum backtest length',
  'Sharpe haircut',
  't-statistic hurdle',
  'Probability of backtest overfitting',
  'Performance degradation',
  'Probability of out-of-sample loss',
  'CPCV out-of-sample paths',
  'Plateau around the best trial',
]

async function readsAsFigures(page: Page, scope: string) {
  const block = page.getByRole('region', { name: 'Is it real' }).getByRole('region', { name: scope })
  const table = block.getByRole('table', { name: `Figures, ${scope}` })
  for (const name of FIGURES) {
    const cells = await table
      .getByRole('row', { name: new RegExp(`^${name}`) })
      .getByRole('cell')
      .allTextContents()
    expect(cells[1], name).not.toBe('')
    expect(cells[4], name).toMatch(/^\d+ trials of (the family|this sweep)/)
    expect(cells.join(' '), name).not.toMatch(/undefined|NaN|null|passed|failed/i)
  }
  await expect(block.getByText(/Best trial: /)).toBeVisible()
  await expect(block.getByText(/\d+ trials; .* sessions/)).toBeVisible()
}

async function openTab(page: Page, name: string) {
  await page.getByRole('tab', { name }).click()
  await expect(page.getByRole('tab', { name })).toHaveAttribute('aria-selected', 'true')
}

async function noAlertInAnyTab(page: Page) {
  for (const tab of await page.getByRole('tab').allTextContents()) {
    await openTab(page, tab)
    await expect(page.getByRole('alert'), tab).toHaveCount(0)
  }
}

test('a leg is added from the option chain, kept as a rule, and the document validates', async ({ page }) => {
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'New strategy')
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the picked leg')
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  const pick = page.getByRole('button', { name: /^CE ₹/ }).first()
  await expect(pick).toBeVisible()
  await pick.click()
  await page
    .getByRole('group', { name: 'Keep the pick as' })
    .getByRole('button', { name: /^Its offset from ATM/ })
    .click()
  await expect(page.getByRole('group', { name: 'Leg 3' })).toBeVisible()
  await expect(page.getByLabel('The document as JSON')).toContainText('"chain_pick"')
  await page.getByRole('button', { name: 'Validate' }).click()
  await expect(page.getByText('The document is valid.')).toBeVisible()
})

test('a run reads its breakdowns and its analysis, drawn by a real worker', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the arriving straddle')
  runPath = new URL(page.url()).pathname
  await page.getByRole('tab', { name: 'Breakdowns' }).click()
  await expect(page.getByRole('table', { name: 'By DTE' })).toBeVisible()
  await page.getByRole('tab', { name: 'Statistics' }).click()
  const analysis = page.getByRole('region', { name: 'Statistics' })
  await expect(analysis.getByRole('table', { name: 'Is the edge real in numbers' })).toBeVisible({ timeout: 60_000 })
  await expect(analysis.getByRole('img', { name: 'Daily P&L histogram' })).toBeVisible()
  await expect(analysis.getByRole('alert')).toHaveCount(0)
  await analysis.getByRole('link', { name: 'Open this analysis' }).click()
  await expect(page.getByRole('heading', { name: /^Analysis:/ })).toBeVisible()
})

test('two runs compare side by side', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the second straddle')
  await fromTheMenu(page, 'Runs')
  await page
    .getByRole('checkbox', { name: /^Compare .*the second straddle/ })
    .first()
    .check()
  await page
    .getByRole('checkbox', { name: /^Compare .*the arriving straddle/ })
    .first()
    .check()
  await page.getByRole('link', { name: 'Compare 2 runs' }).click()
  await expect(page.getByRole('table', { name: 'Headline metrics' })).toBeVisible()
  await expect(page.getByRole('table', { name: 'Daily P&L correlation' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
  const compared = page.getByRole('region', { name: 'The Sharpe ratios compared' })
  await compared.getByRole('button', { name: 'Compare their Sharpe ratios' }).click()
  const difference = compared.getByRole('row', { name: /^compared_sharpe\.difference/ })
  await expect(difference).toBeVisible({ timeout: 60_000 })
  expect((await difference.getByRole('cell').allTextContents())[1]).toBe('needs capital')
  await compared.getByRole('link', { name: 'Open this analysis' }).click()
  await expect(page.getByText(/^Of each run's base view/)).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a day opens from the result with the strategy attached, and it trades', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  await page.goto(runPath)
  await page.getByRole('tab', { name: 'Days' }).click()
  await page.getByRole('cell', { name: DAY }).first().click()
  await expect(page).toHaveURL(/\/replay\?/)
  const run = await (await patiently(() => page.request.get(`/api/v1${runPath}`))).json()
  const posted = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/api/v1/replays'))
  await page.getByRole('button', { name: 'Watch the day' }).click()
  expect((await posted).postDataJSON().strategy).toMatchObject({
    fill_model: run.fill_model,
    fill_delay_seconds: run.fill_delay_seconds,
  })
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '60x' }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  const positions = page.getByRole('region', { name: 'Positions and P&L' })
  await expect(positions.getByRole('group', { name: 'Charges' })).toContainText(SOME_FILLS, { timeout: 60_000 })
  await expect(positions.getByRole('group', { name: 'Charges' })).toContainText('₹')
  await expect(positions.getByRole('group', { name: 'Measured slippage' })).toContainText('₹')
  await expect(positions.getByRole('group', { name: 'Percentage slippage' }).locator('strong')).toHaveText(
    NOT_ZERO_RUPEES,
  )
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a strategy with an expression attaches to a replay and trades', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'New strategy')
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the watched expression')
  await page.getByRole('radiogroup', { name: 'Entry condition' }).getByRole('radio', { name: 'An expression' }).check()
  await page.getByLabel('Expression', { exact: true }).fill('(sma(bar(spot, "1m").close, 2) > 0) and time >= 09:20:00')
  await page.getByLabel('Entries a day, at most').fill('1')
  await expect(page.getByText('No problem in the expression.')).toBeVisible()
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: 'Run the watched expression, version 1' })).toBeVisible()
  await page.goto(`/replay?date=${DAY_WITH_A_BAR_CLOSING_AT_09_20}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: 'the watched expression (NIFTY)' })
  await expect(page.getByRole('option', { name: 'version 1' })).toBeAttached()
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '60x' }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  const positions = page.getByRole('region', { name: 'Positions and P&L' })
  await expect(positions.getByRole('group', { name: 'Charges' })).toContainText(SOME_FILLS, { timeout: 120_000 })
  await expect(positions.getByRole('group', { name: 'Percentage slippage' })).toContainText('unset')
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('the replay reads the chart and the chain at the second shown', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('button', { name: 'Step one second' }).click()
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  const chain = page.getByRole('dialog', { name: 'The option chain at this second' })
  await expect(chain.getByRole('table', { name: 'Option chain' })).toBeVisible()
  await chain.getByRole('button', { name: 'Close' }).click()
  await expect(chain).toHaveCount(0)
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a sweep runs its trials and draws its parameter heatmap', async ({ page }) => {
  test.setTimeout(150_000)
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'New strategy')
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the swept straddle')
  await declareParameter(page, 1, 'sl_pct', '25', '20 30')
  await declareParameter(page, 2, 'mtm_stop', '-600000', '-600000 -900000')
  await page.getByRole('group', { name: 'Leg 1' }).getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await page
    .getByRole('group', { name: 'Leg 1' })
    .getByRole('combobox', { name: 'Stop-loss value: set to' })
    .selectOption('sl_pct')
  await page.getByRole('combobox', { name: 'Overall stop-loss, ₹ of MTM loss: set to' }).selectOption('mtm_stop')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await page.getByRole('link', { name: 'Sweep this version instead' }).click()
  await expect(page.getByLabel('Trial count')).toHaveText('4 trials')
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await roomForJobs(page, RUN_JOBS)
  const started = startedJob(page, 'sweeps')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const sweep = await rowOfStarted(page, started)
  await expect(sweep).toContainText('done', { timeout: 90_000 })
  await sweep.getByRole('link').first().click()
  await expect(page.getByRole('region', { name: 'Sweep result' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Best trial' }).getByRole('group', { name: 'Net P&L' })).toBeVisible()
  await expect(page.getByRole('table', { name: 'Trials' }).getByRole('row')).toHaveCount(5)
  await openTab(page, 'Heatmap')
  const heatmap = page.getByRole('region', { name: 'The parameter heatmap' })
  await expect(heatmap.getByRole('img', { name: 'Net P&L by mtm_stop and sl_pct' })).toBeVisible()
  await openTab(page, 'Is it real')
  await expect(page.getByText('Sharpe ratios here are of the P&L, with no risk-free rate deducted.')).toBeVisible()
  await readsAsFigures(page, 'This sweep')
  await noAlertInAnyTab(page)
})

test('a walk-forward runs its windows, in-sample against out-of-sample', async ({ page }) => {
  test.setTimeout(150_000)
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'Strategies')
  await page.getByRole('link', { name: 'the swept straddle', exact: true }).first().click()
  await page.getByRole('link', { name: 'Set up a sweep' }).click()
  await page.getByRole('checkbox', { name: 'Walk-forward' }).check()
  await page.getByLabel('In-sample days').fill('3')
  await page.getByLabel('Out-of-sample days').fill('2')
  await page.getByLabel('Step days').fill('2')
  await page
    .getByRole('radiogroup', { name: 'Windows' })
    .getByRole('radio', { name: /rolling/i })
    .check()
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await roomForJobs(page, RUN_JOBS)
  const walkStarted = startedJob(page, 'walk-forward')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const sweep = await rowOfStarted(page, walkStarted)
  await expect(sweep).toContainText('done', { timeout: 120_000 })
  await sweep.getByRole('link').first().click()
  await expect(page.getByRole('region', { name: 'Sweep result' })).toBeVisible()
  await openTab(page, 'Walk-forward')
  await expect(page.getByRole('region', { name: 'The walk-forward windows' })).toBeVisible()
  await openTab(page, 'Is it real')
  const windows = page.getByRole('region', { name: 'Is it real' }).getByRole('region', { name: /^Window \d+$/ })
  await expect(windows).toHaveCount(2)
  for (const name of await windows.getByRole('heading').allTextContents()) {
    await readsAsFigures(page, name)
  }
  await noAlertInAnyTab(page)
})

test('at 375 px the sweep result keeps to the screen in each of its tabs', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.goto('/jobs')
  await page
    .getByRole('row', { name: /^Walk-forward / })
    .first()
    .getByRole('link')
    .first()
    .click()
  await expect(page.getByRole('region', { name: 'Sweep result' })).toBeVisible()
  await page.setViewportSize(PHONE)
  for (const tab of SWEEP_TABS) {
    await openTab(page, tab)
    await page.waitForLoadState('networkidle')
    const width = await page.evaluate(() => document.documentElement.scrollWidth)
    expect(width, `the ${tab} tab`).toBeLessThanOrEqual(PHONE.width)
  }
})

test('a sweep is analysed again', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await page.goto('/jobs')
  await page
    .getByRole('row', { name: /^Sweep / })
    .first()
    .getByRole('link')
    .first()
    .click()
  await openTab(page, 'Analysis')
  const analysis = page.getByRole('region', { name: 'The analysis' })
  await expect(analysis.getByText(/^analysis (queued|running)/)).toHaveCount(0, { timeout: 90_000 })
  await analysis.getByRole('button', { name: 'Analyse again' }).click()
  const again = page.getByRole('dialog', { name: 'Analyse the sweep again' }).getByRole('group', { name: 'Analyse again' })
  await again.getByLabel('Kind').selectOption('validation')
  await roomForJobs(page, ONE_JOB)
  await again.getByRole('button', { name: 'Analyse again' }).click()
  await expect(again.getByText(/^analysis requested/)).toBeVisible()
  await expect(analysis.getByText(/^analysis (queued|running)/)).toHaveCount(0, { timeout: 90_000 })
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('the jobs page gives a finished job its three times', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.goto('/jobs')
  const table = page.getByRole('table', { name: 'Jobs' })
  const row = table.getByRole('row', { name: /^Sweep / }).first()
  await expect(row).toBeVisible()
  expect((await table.getByRole('columnheader').allTextContents()).slice(4, 8)).toEqual([
    'Created',
    'Started',
    'Finished',
    'Duration',
  ])
  for (const time of (await row.getByRole('cell').allTextContents()).slice(4, 7)) {
    expect(time).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}/)
  }
})

test('a BTST walk-forward keeps its embargo and says what it purged', async ({ page }) => {
  test.setTimeout(240_000)
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'New strategy')
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the carried straddle')
  await page.getByRole('combobox', { name: 'Strategy type' }).selectOption('btst')
  await page.getByLabel('Exit next day at').fill('09:16:00')
  await declareParameter(page, 1, 'sl_pct', '25', '20 30')
  await page.getByRole('group', { name: 'Leg 1' }).getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await page
    .getByRole('group', { name: 'Leg 1' })
    .getByRole('combobox', { name: 'Stop-loss value: set to' })
    .selectOption('sl_pct')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await page.getByRole('link', { name: 'Sweep this version instead' }).click()
  await page.getByRole('checkbox', { name: 'Walk-forward' }).check()
  await page.getByLabel('In-sample days').fill('2')
  await page.getByLabel('Out-of-sample days').fill('1')
  await page.getByLabel('Step days').fill('1')
  await page
    .getByRole('radiogroup', { name: 'Windows' })
    .getByRole('radio', { name: /rolling/i })
    .check()
  await expect(
    page.getByText(
      /^Everything entered at or after the first spanning trade's decision is held out.* an embargo of 1 session follows$/,
    ),
  ).toBeVisible()
  await expect(page.getByLabel('Trial count')).toContainText(/in each of \d+ windows?/)
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await roomForJobs(page, RUN_JOBS)
  const walkStarted = startedJob(page, 'walk-forward')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const walked = await rowOfStarted(page, walkStarted)
  await expect(walked).toContainText('done', { timeout: 180_000 })
  await walked.getByRole('link').first().click()
  await openTab(page, 'Walk-forward')
  const windows = page.getByRole('region', { name: 'The walk-forward windows' })
  await expect(windows.getByText('Embargo: 1 session between each in-sample and its out-of-sample')).toBeVisible()
  await expect(
    windows.getByRole('cell', { name: /^\d+ trades? held out from the first spanning trade's decision on$/ }).first(),
  ).toBeVisible()
  await openTab(page, 'Analysis')
  const analysis = page.getByRole('region', { name: 'The analysis' })
  await expect(
    analysis.getByText(/^Purge: everything entered at or after the first spanning trade's decision is held out/),
  ).toBeVisible({ timeout: 60_000 })
  await expect(analysis.getByText(/^Trades dropped at the tested windows' ends: \d+$/)).toBeVisible()
  await expect(analysis.getByRole('img', { name: 'Stitched out-of-sample equity' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a hold-out locks a strategy out of its days, and is spent once', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the held straddle')
  await fromTheMenu(page, 'Strategies')
  await page.getByRole('link', { name: 'the held straddle', exact: true }).first().click()
  await page.getByRole('tab', { name: 'Hold-out' }).click()
  const holdout = page.getByRole('group', { name: 'Hold-out' })
  await holdout.getByLabel('Hold-out from').fill('2026-10-27')
  await holdout.getByLabel('Hold-out to').fill(DAY)
  await holdout.getByRole('button', { name: 'Lock a hold-out' }).click()
  await holdout.getByRole('button', { name: 'Yes, lock it' }).click()
  await expect(holdout.getByText(/^Locked: 2026-10-27 to 2026-10-28/)).toBeVisible()

  await page.getByRole('link', { name: 'Set up a run' }).click()
  const range = page.getByRole('group', { name: 'The range' })
  await expect(range.getByText(/^These dates touch this strategy's locked hold-out, 2026-10-27 to 2026-10-28\./)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Start' })).toBeDisabled()

  await page.goBack()
  await page.getByRole('tab', { name: 'Hold-out' }).click()
  const locked = page.getByRole('group', { name: 'Hold-out' })
  await locked.getByLabel('Fill delay, seconds').fill('2')
  await locked.getByRole('button', { name: 'Spend the hold-out' }).click()
  const spent = page.waitForResponse((response) => response.request().method() === 'POST' && /\/spend$/.test(response.url()))
  await locked.getByRole('button', { name: 'Yes, spend it' }).click()
  const { run_id: id } = await (await spent).json()
  await expect(page).toHaveURL(/\/(jobs|runs)/)
  const run = await (await patiently(() => page.request.get(`/api/v1/runs/${id}`))).json()
  expect([run.fill_model, run.fill_delay_seconds]).toEqual(['next_touch', 2])
})
