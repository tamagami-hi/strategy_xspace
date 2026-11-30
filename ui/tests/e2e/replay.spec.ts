import { type Page, expect, test } from '@playwright/test'
import { fromTheMenu, closeTheSessionToday, csrfOf, signedInAsAdmin } from './support'

const PHONE = { width: 375, height: 812 }
const DESKTOP = { width: 1280, height: 800 }
const WIDE = { width: 1600, height: 900 }
const DAY = '2026-10-28'
const LATE_PLAN = 'the replay plan'
const PLAN_STARTS = '2026-10-29'

async function enterTheLatePlan(page: Page) {
  const plans = (await (await page.request.get('/api/v1/brokerage-plans')).json()) as { items: { name: string }[] }
  if (plans.items.some((row) => row.name === LATE_PLAN)) {
    return
  }
  const entered = await page.request.post('/api/v1/admin/brokerage-plans', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: {
      name: LATE_PLAN,
      instrument_kind: 'index_option',
      per_order_paise: 2000,
      pct: null,
      cap_paise: null,
      effective_from: PLAN_STARTS,
      note: null,
    },
  })
  expect(entered.status()).toBe(201)
}

async function savedStraddle(page: Page, name: string) {
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(name)
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${name}, version 1` })).toBeVisible()
}

test('at 375 px the replay keeps to the screen, the chart first and the chain in a drawer', async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.setViewportSize(PHONE)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('button', { name: 'Step one second' }).click()
  await page.getByRole('button', { name: 'Show panel' }).click()
  await page.waitForLoadState('networkidle')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(PHONE.width)
  const chart = await page.getByRole('region', { name: 'Chart 1' }).boundingBox()
  const events = await page.getByRole('region', { name: "The strategy's events" }).boundingBox()
  expect(chart && events && chart.y < events.y).toBe(true)
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  const chain = page.getByRole('dialog', { name: 'The option chain at this second' })
  await expect(chain.getByRole('table', { name: 'Option chain' })).toBeVisible()
  await expect(chain).toBeInViewport()
  await page.keyboard.press('Escape')
  await expect(chain).toHaveCount(0)
})

test('at 1,280 px the whole option chain shows, no column behind a sideways scroll', async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.setViewportSize(DESKTOP)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('button', { name: 'Step one second' }).click()
  await page.getByRole('button', { name: 'Show the option chain' }).click()
  const table = page.getByRole('dialog', { name: 'The option chain at this second' }).getByRole('table', { name: 'Option chain' })
  await expect(table).toBeVisible()
  const widths = await table.evaluate((node) => ({ table: node.scrollWidth, shown: node.parentElement?.clientWidth ?? 0 }))
  expect(widths.table).toBeLessThanOrEqual(widths.shown)
})

test('on a wide screen the strip keeps to one row with a long strategy name, and says no play state', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  const name = 'a strategy whose long name would push the strip onto a second row on a wide screen'
  await savedStraddle(page, name)
  await page.setViewportSize(WIDE)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${name} (NIFTY)` })
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toBeVisible()
  const strip = page.getByRole('group', { name: 'The day watched' })
  const middle = async (found: ReturnType<Page['locator']>) => {
    const box = await found.boundingBox()
    return box ? box.y + box.height / 2 : Number.NaN
  }
  const across = Math.abs((await middle(clock)) - (await middle(strip.getByRole('button', { name: /Full screen/ }))))
  expect(across).toBeLessThan(16)
  await expect(strip.getByText(/Paused|Playing at/)).toHaveCount(0)
  await expect(strip.getByText(/^Watching /)).toBeVisible()
})

test("the replay's picker delays a strategy's fills by whole seconds, 0 being the same touch", async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the delayed replay')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: 'Run the delayed replay, version 1' })).toBeVisible()
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: 'the delayed replay (NIFTY)' })
  const delay = page.getByLabel('Fill delay, seconds')
  const fillsAt = page.getByRole('combobox', { name: 'Fills at' })
  await expect(delay).toHaveValue('1')
  await delay.fill('0')
  await expect(fillsAt.locator('option:checked')).toHaveText("the same second's bid or ask, optimistic")
  await delay.fill('')
  await expect(page.getByText('The fill delay is a whole number of seconds, 0 or more')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Watch the day' })).toBeDisabled()
  await delay.fill('3')
  await expect(fillsAt.locator('option:checked')).toHaveText("next second's bid or ask")
  const posted = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/api/v1/replays'))
  await page.getByRole('button', { name: 'Watch the day' }).click()
  expect((await posted).postDataJSON().strategy).toMatchObject({ fill_model: 'next_touch', fill_delay_seconds: 3 })
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test("a press the session's limit refused is sent again after its Retry-After, so the replay plays", async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  let refused = 0
  await page.route('**/api/v1/replays/*/control', async (route) => {
    if (refused > 0) {
      await route.continue()
      return
    }
    refused += 1
    await route.fulfill({
      status: 429,
      headers: { 'Retry-After': '1' },
      contentType: 'application/json',
      body: JSON.stringify({
        error: { code: 'rate_limited', message: 'this session has reached 20 requests a second with a burst of 40' },
      }),
    })
  })
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible()
  expect(refused).toBe(1)
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test("the replay's picker offers a brokerage plan, names one with no row for the day, and charges by it", async ({ page }) => {
  test.setTimeout(60_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await enterTheLatePlan(page)
  await savedStraddle(page, 'the planned replay')
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: 'the planned replay (NIFTY)' })
  const plan = page.getByRole('combobox', { name: 'Brokerage plan' })
  await plan.selectOption({ label: `${LATE_PLAN}, index_option, from ${PLAN_STARTS}` })
  await expect(page.getByRole('note').filter({ hasText: LATE_PLAN })).toHaveText(
    `${LATE_PLAN} has no row in force for index options in the range, so brokerage, GST and every net figure read unknown on their fills. Choose a plan in force from ${DAY}, or none (excl. brokerage).`,
  )
  const posted = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/api/v1/replays'))
  await page.getByRole('button', { name: 'Watch the day' }).click()
  expect((await posted).postDataJSON().strategy.brokerage_plan_id).toEqual(expect.any(Number))
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await expect(page.getByRole('group', { name: 'Charges' })).toContainText(`brokerage by ${LATE_PLAN}`)
  await expect(page.getByRole('alert')).toHaveCount(0)
})
