import { type Page, expect, test } from '@playwright/test'
import { menuClosed } from './replayFrame'
import { closeTheSessionToday, signedInAsAdmin } from './support'

const VIEWPORT = { width: 1280, height: 800 }
const DAY = '2026-10-26'
const LAYOUTS = [
  ['One chart', 1],
  ['Two charts side by side', 2],
  ['Two charts, one above the other', 2],
  ['One large chart and two small', 3],
  ['Four charts', 4],
] as const
const SEEKS = [300, 301, 553, 1801, 8837, 13844, 17101, 21601, 22499]
const OPEN_SECONDS = 9 * 3600 + 15 * 60
const LOW_PAISE = 200_000
const HIGH_PAISE = 10_199_999
const LONGEST_VWAP_PAISE = 99_999_999
const STRADDLE_SERIES = /\/api\/v1\/replays\/[^/]+\/series\?of=(atm_)?straddle(_vwap)?(&|$)/
const HUNDREDTHS = 100

interface SeriesBody {
  value: (number | null)[]
}

function clockOf(seconds: number) {
  const total = OPEN_SECONDS + seconds
  return [Math.floor(total / 3600), Math.floor(total / 60) % 60, total % 60].map((part) => String(part).padStart(2, '0')).join(':')
}

function longestOf(at: number, vwap: boolean) {
  if (vwap) {
    return at % 2 === 0 ? LONGEST_VWAP_PAISE : null
  }
  return at % 2 === 0 ? LOW_PAISE : HIGH_PAISE
}

async function withTheLongestValues(page: Page) {
  await page.route(STRADDLE_SERIES, async (route) => {
    const reply = await route.fetch()
    const body = (await reply.json()) as SeriesBody
    const vwap = route.request().url().includes('_vwap')
    await route.fulfill({ response: reply, json: { ...body, value: body.value.map((_, at) => longestOf(at, vwap)) } })
  })
}

async function seekTo(page: Page, seconds: number) {
  const slider = page.getByRole('slider', { name: 'Seek' })
  const first = Number(await slider.getAttribute('min'))
  await slider.fill(String(first + seconds * 1000))
  await slider.press('Shift')
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText(clockOf(seconds))
}

function legendHeights(page: Page) {
  return page.evaluate((hundredths) => {
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    return [...document.querySelectorAll('section[aria-label^="Chart "] p:has(> strong)')].map(
      (legend) => Math.round((legend.getBoundingClientRect().height / rem) * hundredths) / hundredths,
    )
  }, HUNDREDTHS)
}

async function withVwap(page: Page, pane: number, label: string) {
  const chart = page.getByRole('region', { name: `Chart ${pane}`, exact: true })
  await chart.getByRole('combobox', { name: 'Chart of' }).selectOption({ label })
  await chart.getByRole('button', { name: /^Indicators/ }).click()
  await chart.getByRole('checkbox', { name: 'VWAP' }).check()
  await menuClosed(page)
  return chart.locator('[data-vwap]')
}

test("at 1280 every chart's legend keeps one height from the first candle to the last, in every layout, with the longest values", async ({ page }) => {
  test.setTimeout(240_000)
  await page.setViewportSize(VIEWPORT)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await withTheLongestValues(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText('09:15:00')
  const seen = new Set<string>()
  const atmSeen = new Set<string>()
  for (const [layout, panes] of LAYOUTS) {
    await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: layout }).click()
    await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(panes)
    const vwap = await withVwap(page, 1, 'Straddle at a strike')
    const atm = panes > 1 ? await withVwap(page, 2, 'ATM straddle') : null
    const heights: number[][] = []
    for (const seconds of SEEKS) {
      await seekTo(page, seconds)
      await expect(page.getByText('Reading the day…')).toHaveCount(0)
      await expect(vwap).toHaveText(/^VWAP (unknown|9,99,999\.99)$/)
      seen.add((await vwap.textContent()) ?? '')
      if (atm !== null) {
        await expect(atm).toHaveText(/^VWAP (unknown|9,99,999\.99)$/)
        atmSeen.add((await atm.textContent()) ?? '')
      }
      seen.add((await page.getByRole('region', { name: 'Chart 1', exact: true }).locator('p:has(> strong)').textContent()) ?? '')
      heights.push(await legendHeights(page))
    }
    heights.forEach((each, at) => expect(each, `${layout}, the legends at ${clockOf(SEEKS[at])} against the first candle's`).toEqual(heights[0]))
  }
  const read = [...seen].join(' | ')
  expect(read, 'the longest change was shown').toContain('+99,999.99 (+5000.00%)')
  expect(read, 'the longest price was shown').toContain('1,01,999.99')
  expect(read, 'the longest VWAP and its unknown were shown').toMatch(/VWAP 9,99,999\.99.*VWAP unknown|VWAP unknown.*VWAP 9,99,999\.99/)
  expect([...atmSeen], 'the ATM chart showed the longest VWAP').toContain('VWAP 9,99,999.99')
})
