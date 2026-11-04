import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
let runPath = ''

const FIGURES = [
  'Deflated Sharpe ratio',
  'Minimum backtest length',
  'Sharpe haircut',
  't-statistic hurdle',
  'Probability of backtest overfitting',
  'Performance degradation',
  'Probability of out-of-sample loss',
  'Plateau around the best trial',
]

async function readsAsFigures(page: Page, scope: string) {
  const block = page.getByRole('region', { name: 'Is it real' }).getByRole('group', { name: scope })
  const table = block.getByRole('table', { name: `Figures, ${scope}` })
  for (const name of FIGURES) {
    const cells = await table.getByRole('row', { name: new RegExp(`^${name}`) }).getByRole('cell').allTextContents()
    expect(cells[1], name).not.toBe('')
    expect(cells[4], name).toMatch(/^\d+ trials of (the family|this sweep)/)
    expect(cells.join(' '), name).not.toMatch(/undefined|NaN|null|passed|failed/i)
  }
  await expect(block.getByText(/Best trial: /)).toBeVisible()
  await expect(block.getByText(/\d+ trials; .* sessions/)).toBeVisible()
}

async function declareParameter(page: Page, number: number, name: string, value: string, values: string) {
  await page.getByRole('button', { name: 'Add a parameter' }).click()
  const parameter = page.getByRole('group', { name: `Parameter ${number}` })
  await parameter.getByLabel('Parameter name').fill(name)
  await parameter.getByLabel('Value', { exact: true }).fill(value)
  await parameter.getByRole('combobox', { name: 'Sweep' }).selectOption('values')
  await parameter.getByLabel('Sweep values').fill(values)
}

test('a leg is added from the option chain, kept as a rule, and the document validates', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.getByRole('link', { name: 'New strategy' }).click()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  const pick = page.getByRole('button', { name: /^CE ₹/ }).first()
  await expect(pick).toBeVisible()
  await pick.click()
  await page.getByRole('group', { name: 'Keep the pick as' }).getByRole('button', { name: /^Its offset from ATM/ }).click()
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
  await page.getByRole('tab', { name: 'Analysis' }).click()
  const analysis = page.getByRole('region', { name: 'Analysis' })
  await expect(analysis.getByRole('table', { name: 'The analysis in numbers' })).toBeVisible({ timeout: 60_000 })
  await expect(analysis.getByRole('alert')).toHaveCount(0)
  await analysis.getByRole('link', { name: 'Open this analysis' }).click()
  await expect(page.getByRole('heading', { name: /^Analysis:/ })).toBeVisible()
})

test('two runs compare side by side', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the second straddle')
  await page.getByRole('link', { name: 'Runs', exact: true }).click()
  await page.getByRole('checkbox', { name: /^Compare .*the second straddle/ }).first().check()
  await page.getByRole('checkbox', { name: /^Compare .*the arriving straddle/ }).first().check()
  await page.getByRole('link', { name: 'Compare 2 runs' }).click()
  await expect(page.getByRole('table', { name: 'Headline metrics' })).toBeVisible()
  await expect(page.getByRole('table', { name: 'Daily P&L correlation' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a day opens from the result with the strategy attached, and it trades', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  await page.goto(runPath)
  await page.getByRole('tab', { name: 'Days' }).click()
  await page.getByRole('cell', { name: DAY }).first().click()
  await expect(page).toHaveURL(/\/replay\?/)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '60x' }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('region', { name: 'Positions and P&L' }).getByRole('group', { name: 'Charges' })).toContainText('₹', { timeout: 60_000 })
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('the replay reads the chart and the chain at the second shown', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('button', { name: 'Step one second' }).click()
  const chain = page.getByRole('region', { name: 'The option chain at this second' })
  await chain.getByRole('button').first().click()
  await expect(chain.getByRole('table', { name: 'Option chain' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a sweep runs its trials and draws its parameter heatmap', async ({ page }) => {
  test.setTimeout(150_000)
  await signedInAsAdmin(page)
  await page.getByRole('link', { name: 'New strategy' }).click()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the swept straddle')
  await declareParameter(page, 1, 'sl_pct', '25', '20 30')
  await declareParameter(page, 2, 'mtm_stop', '-600000', '-600000 -900000')
  await page.getByRole('group', { name: 'Leg 1' }).getByRole('combobox', { name: 'Stop-loss value: set to' }).selectOption('sl_pct')
  await page.getByRole('combobox', { name: 'Overall stop-loss, ₹ of MTM loss: set to' }).selectOption('mtm_stop')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await page.getByRole('link', { name: 'Sweep this version instead' }).click()
  await expect(page.getByLabel('Trial count')).toHaveText('4 trials')
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const sweep = page.getByRole('row', { name: /^Sweep / }).first()
  await expect(sweep).toContainText('done', { timeout: 90_000 })
  await sweep.getByRole('link').first().click()
  await expect(page.getByRole('region', { name: 'Sweep result' })).toBeVisible()
  await expect(page.getByRole('group', { name: 'Best trial' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'The parameter heatmap' }).getByRole('img')).toBeVisible()
  await expect(page.getByText('Sharpe ratios here are of the P&L, with no risk-free rate deducted.')).toBeVisible()
  await readsAsFigures(page, 'This sweep')
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a walk-forward runs its windows, in-sample against out-of-sample', async ({ page }) => {
  test.setTimeout(150_000)
  await signedInAsAdmin(page)
  await page.getByRole('link', { name: 'Strategies', exact: true }).click()
  await page.getByRole('link', { name: 'the swept straddle', exact: true }).first().click()
  await page.getByRole('link', { name: 'Set up a sweep' }).click()
  await page.getByRole('checkbox', { name: 'Walk-forward' }).check()
  await page.getByLabel('In-sample days').fill('3')
  await page.getByLabel('Out-of-sample days').fill('2')
  await page.getByLabel('Step days').fill('2')
  await page.getByRole('radiogroup', { name: 'Windows' }).getByRole('radio', { name: /rolling/i }).check()
  await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page).toHaveURL(/\/jobs$/)
  const sweep = page.getByRole('row', { name: /^Walk-forward / }).first()
  await expect(sweep).toContainText('done', { timeout: 120_000 })
  await sweep.getByRole('link').first().click()
  await expect(page.getByRole('region', { name: 'Sweep result' })).toBeVisible()
  await expect(page.getByRole('region', { name: /[Ww]indows/ })).toBeVisible()
  const first = page.getByRole('region', { name: 'Is it real' }).getByRole('group', { name: /^Window \d+$/ }).first()
  await expect(first).toBeVisible()
  await readsAsFigures(page, (await first.getByRole('heading').textContent()) ?? '')
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a hold-out locks a strategy out of its days, and is spent once', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the held straddle')
  await page.getByRole('link', { name: 'Strategies', exact: true }).click()
  await page.getByRole('link', { name: 'the held straddle', exact: true }).first().click()
  const holdout = page.getByRole('group', { name: 'Hold-out' })
  await holdout.getByLabel('Hold-out from').fill('2026-10-27')
  await holdout.getByLabel('Hold-out to').fill(DAY)
  await holdout.getByRole('button', { name: 'Lock a hold-out' }).click()
  await holdout.getByRole('button', { name: 'Yes, lock it' }).click()
  await expect(holdout.getByText(/^Locked: 2026-10-27 to 2026-10-28/)).toBeVisible()

  await page.getByRole('link', { name: 'Set up a run' }).click()
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page.getByRole('alert')).toContainText(/hold-out|2026-10-27/i)

  await page.goBack()
  const locked = page.getByRole('group', { name: 'Hold-out' })
  await locked.getByRole('button', { name: 'Spend the hold-out' }).click()
  await locked.getByRole('button', { name: 'Yes, spend it' }).click()
  await expect(page).toHaveURL(/\/(jobs|runs)/)
})
