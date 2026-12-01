import { type Locator, type Page, expect, test } from '@playwright/test'
import { type ReplaySeriesReply, daySeries, reachedBy } from '../../src/replay/charts/daySeries'
import { ATM_VWAP_TITLE } from '../../src/replay/charts/usePaneIndicators'
import { FIXTURE_HOOK_MS, FIXTURE_ORIGIN, loaded, read, signedIn, startFixtureApp, stopFixtureApp } from './fixtureApp'
import { MINUTES_DAY, writeMinutesArchive } from './minutesDay'
import { menuClosed } from './replayFrame'

const VIEWPORT = { width: 1280, height: 800 }
const PRICE = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
const SWEEP_STEPS = 500
const EDGE = 2
const LAST_SECOND = '09:19:05'

declare global {
  interface Window {
    __vwapTexts: Set<string>
  }
}

let fixture: Awaited<ReturnType<typeof startFixtureApp>> | undefined

test.beforeAll(async () => {
  test.setTimeout(FIXTURE_HOOK_MS)
  fixture = await startFixtureApp({ env: { SSP_ARCHIVE_DIR: writeMinutesArchive() } })
})

test.afterAll(async () => {
  await stopFixtureApp(fixture)
})

function watchVwapTexts(page: Page) {
  return page.evaluate(() => {
    const texts = new Set<string>()
    window.__vwapTexts = texts
    const pane = document.querySelector('section[aria-label="Chart 1"]')
    const note = () => {
      const shown = pane?.querySelector('[data-vwap]')?.textContent
      if (shown) {
        texts.add(shown)
      }
    }
    note()
    new MutationObserver(note).observe(pane as Node, { subtree: true, childList: true, characterData: true })
  })
}

async function seenWhileSwept(page: Page, canvas: Locator) {
  await page.evaluate(() => window.__vwapTexts.clear())
  const box = await canvas.boundingBox()
  if (box === null) {
    throw new Error('the chart is not on the page')
  }
  for (let step = 0; step <= SWEEP_STEPS; step += 1) {
    await page.mouse.move(box.x + EDGE + ((box.width - 2 * EDGE) * step) / SWEEP_STEPS, box.y + box.height / 2)
  }
  await page.mouse.move(0, 0)
  return page.evaluate(() => [...window.__vwapTexts].sort())
}

test("the ATM straddle chart draws the one ATM VWAP of the day, through its strike changes, its legend naming no strike", async ({ browser }) => {
  test.setTimeout(120_000)
  const context = await browser.newContext({ baseURL: FIXTURE_ORIGIN, viewport: VIEWPORT })
  const page = await context.newPage()
  await signedIn(page)
  await loaded(page, `/replay?date=${MINUTES_DAY}&underlying=NIFTY`)
  const opening = page.waitForResponse((reply) => reply.request().method() === 'POST' && new URL(reply.url()).pathname === '/api/v1/replays')
  const vwapReads: string[] = []
  page.on('request', (request) => {
    if (request.url().includes('_vwap')) {
      vwapReads.push(new URL(request.url()).search)
    }
  })
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const { replay_id: id } = (await (await opening).json()) as { replay_id: string }
  const chart = page.getByRole('region', { name: 'Chart 1', exact: true })
  await chart.getByRole('combobox', { name: 'Chart of' }).selectOption({ label: 'ATM straddle' })
  await chart.getByRole('group', { name: 'Timeframe' }).getByRole('button', { name: '1s' }).click()
  await chart.getByRole('button', { name: /^Indicators/ }).click()
  await chart.getByRole('checkbox', { name: 'VWAP' }).check()
  await menuClosed(page)
  const slider = page.getByRole('slider', { name: 'Seek' })
  await slider.fill((await slider.getAttribute('max')) ?? '')
  await slider.press('Shift')
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText(LAST_SECOND)
  await chart.getByRole('button', { name: 'Fit' }).click()
  const atm = daySeries(await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=atm_straddle`))
  const served = daySeries(await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=atm_straddle_vwap`))
  expect(new Set(atm.strike).size, 'the ATM strike moves on the written day').toBeGreaterThan(1)
  const shown = atm.ts.filter((_, at) => atm.value[at] !== null)
  const expected = [
    ...new Set(
      shown.map((ts) => {
        const value = served.value[reachedBy(served.ts, ts) - 1]
        return `VWAP ${value === null || value === undefined ? 'unknown' : PRICE.format(value)}`
      }),
    ),
  ].sort()
  expect(expected.filter((text) => /VWAP \d/.test(text)).length, 'known values are compared').toBeGreaterThan(1)
  const slot = chart.locator('[data-vwap]')
  await expect(slot).toHaveAttribute('title', ATM_VWAP_TITLE)
  await expect(slot).not.toHaveText(/ at | now/)
  await watchVwapTexts(page)
  const canvas = chart.getByRole('img', { name: 'NIFTY ATM straddle' })
  expect(await seenWhileSwept(page, canvas), 'every VWAP the legend reads is the served ATM VWAP at its candle').toEqual(expected)
  expect([...new Set(vwapReads)], 'the chart reads the one ATM series, never a strike').toEqual(['?of=atm_straddle_vwap'])
  await context.close()
})
