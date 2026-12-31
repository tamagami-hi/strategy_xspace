import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Locator, type Page, expect, test } from '@playwright/test'
import type { LiveStatus } from '../../src/api/types/live'
import { fromTheMenu, signedInAsAdmin } from './support'
import { EXPIRY_DAY, PAST_DAY, SECONDS_DAY, THE_OFFER } from './whatifDay'
import { SIZES, THEMES, faultsOf, tooNarrowBy, wears } from './whatifLook'
import { LIVE_OFF, MadeServer } from './whatifServer'

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/whatif/shots/', import.meta.url))
const TABS = [
  ['Charts', 'Charts'],
  ['Lines', 'Lines'],
  ['Chain', 'Chain'],
  ['Why', 'Why'],
  ['Time', 'Time'],
  ['Turns', 'Days that turn'],
  ['Basis', 'What it rests on'],
  ['Table', 'Table'],
  ['Dictionary', 'What the words mean'],
] as const
const TODAY = '2026-12-28'
const at = (clock: string) => Date.parse(`${TODAY}T${clock}+05:30`)

const LIVE: LiveStatus = {
  ...LIVE_OFF,
  now_ts: at('09:57:10'),
  date: TODAY,
  state: 'live',
  opens_ts: at('09:15:00'),
  closes_ts: at('15:30:00'),
  missing_settings: [],
  since_ts: at('09:10:02'),
  last_price: { ts: at('09:57:08'), from: 'line' },
  underlyings: [
    { underlying: 'NIFTY', expiry: '2026-12-29', minutes: 42, missing_minutes: [at('09:31:00'), at('09:32:00')], refused: null },
    { underlying: 'SENSEX', expiry: '2026-12-31', minutes: 42, missing_minutes: [], refused: null },
  ],
}
const FROM_THE_FILE: LiveStatus = {
  ...LIVE,
  reason: 'not_set_up',
  last_price: { ts: at('09:57:08'), from: 'file' },
  missing_settings: ['TOKEN_URL', 'TOKEN_CF_CLIENT_ID', 'TOKEN_CF_CLIENT_SECRET', 'TOKEN_TOTP_SEED', 'KITE_API_KEY', 'KITE_USER_ID'].map((name) => `SSP_LIVE_${name}`),
}
const TWO_LINES_REM = 2.75
const ROOM_PX = 1.5
const ROLLING = /^Each path changes to the strike at its own money/
const CLOSED: LiveStatus = {
  ...LIVE,
  now_ts: at('15:31:00'),
  state: 'closed',
  snapshots: [{ underlying: 'NIFTY', date: TODAY, minute_ts: at('15:29:00'), archive: { minutes_compared: 375, minutes_differ: 2, prices: null } }],
}

function chart(page: Page, name: string) {
  return page.getByRole('region', { name: new RegExp(`^Chart \\d+ of \\d+: ${name}$`) })
}

function data(page: Page) {
  return page.getByRole('group', { name: 'The data' })
}

async function remsHigh(line: Locator) {
  return line.evaluate((held) => held.getBoundingClientRect().height / Number.parseFloat(getComputedStyle(document.documentElement).fontSize))
}

async function boxOf(held: Locator) {
  const box = await held.boundingBox()
  expect(box).not.toBeNull()
  return box ?? { x: 0, y: 0, width: 0, height: 0 }
}

function groundOf(held: Locator) {
  return held.evaluate((each) => getComputedStyle(each).backgroundColor)
}

function token(page: Page, name: string) {
  return page.evaluate((asked) => {
    const probe = document.createElement('i')
    probe.style.backgroundColor = `var(${asked})`
    document.body.append(probe)
    const colour = getComputedStyle(probe).backgroundColor
    probe.remove()
    return colour
  }, name)
}

function standing(page: Page) {
  return page.getByRole('group', { name: 'Where it stands' })
}

async function signedInWith(page: Page, live = LIVE_OFF) {
  const server = new MadeServer(page)
  server.live = live
  await server.answers()
  await signedInAsAdmin(page)
  return server
}

async function opened(page: Page, server: MadeServer) {
  await page.goto(`/what-if?underlying=NIFTY&date=${PAST_DAY}&minute=09:45`)
  await expect(chart(page, 'NIFTY spot')).toBeVisible()
  await server.tell()
  await expect(standing(page).getByText('The picture stands on 09:45')).toBeVisible()
}

async function playedTo(page: Page, server: MadeServer, minutes: number, clock: string) {
  await server.goOn(minutes)
  await expect(standing(page).getByText(`The picture stands on ${clock}`)).toBeVisible()
}

async function looksRight(page: Page, name: string) {
  mkdirSync(SHOTS, { recursive: true })
  await expect(page.getByText('Reading the day…')).toHaveCount(0)
  await page.mouse.move(0, 0)
  await page.screenshot({ path: `${SHOTS}${name}.png` })
  expect(await faultsOf(page), name).toEqual([])
}

test('a question is set from the menu, and a day is played on two charts', async ({ page }) => {
  const server = await signedInWith(page)
  await fromTheMenu(page, 'What if')
  await expect(page.getByRole('heading', { level: 1, name: 'What if' })).toBeVisible()
  await expect(data(page).getByText('Live data is off.')).toBeVisible()
  await data(page).getByRole('button', { name: 'By the second' }).click()
  await expect(page.getByRole('option', { name: `${PAST_DAY}: held by the minute alone` })).toBeDisabled()
  await expect(page.getByRole('option', { name: SECONDS_DAY, exact: true })).toBeEnabled()
  await data(page).getByRole('button', { name: 'By the minute' }).click()
  await page.getByRole('combobox', { name: 'Day' }).selectOption(PAST_DAY)
  await page.getByLabel('Minute', { exact: true }).fill('09:45')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(chart(page, 'NIFTY spot')).toBeVisible()
  await expect(chart(page, 'NIFTY ATM straddle')).toBeVisible()
  await expect(page).toHaveURL(new RegExp(`date=${PAST_DAY}.*seed=417`))
  await server.tell()
  await expect(standing(page).getByText('Tried on open days, not yet on unseen ones')).toBeVisible()
  const filling = () => page.evaluate(() => document.fullscreenElement?.getAttribute('aria-label') ?? null)
  await page.getByRole('button', { name: 'Full screen' }).click()
  await expect.poll(filling).toBe('What if')
  await page.getByRole('button', { name: 'Full screen' }).click()
  await expect.poll(filling).toBeNull()
  const speeds = page.getByRole('group', { name: 'Speed' })
  await expect(speeds.getByRole('button')).toHaveText(['1x', '2x', '5x', '10x', '30x', '60x'])
  await speeds.getByRole('button', { name: '30x' }).click()
  await expect.poll(() => server.count(/^POST .*\/control$/)).toBeGreaterThan(1)
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible()
  await playedTo(page, server, 3, '09:48')
  await page.getByRole('button', { name: 'Pause' }).click()
  await expect(page.getByRole('button', { name: 'Play' })).toBeVisible()
})

test('every tab opens on the same picture', async ({ page }) => {
  const server = await signedInWith(page)
  await opened(page, server)
  await playedTo(page, server, 16, '10:01')
  for (const [name, title] of TABS) {
    await page.getByRole('tab', { name, exact: true }).click()
    const panel = page.getByRole('tabpanel', { name: title })
    await expect(panel).toBeVisible()
    await expect(panel.getByRole('alert')).toHaveCount(0)
    await expect(panel).not.toHaveText('')
  }
})

test('the charts of the column are square, with the plus in the middle below them and no sentence inside', async ({ page }) => {
  const server = await signedInWith(page)
  await opened(page, server)
  const column = page.getByRole('tabpanel', { name: 'Charts' })
  const small = chart(page, 'NIFTY ATM IV')
  const plus = column.getByRole('button', { name: 'Add a chart' })
  const isSquare = async () => {
    const { width, height } = await boxOf(small)
    return Math.abs(width - height) <= ROOM_PX
  }
  const isCentred = async () => {
    const [button, above] = [await boxOf(plus), await boxOf(small)]
    return Math.abs(button.x + button.width / 2 - above.x - above.width / 2) <= ROOM_PX
  }
  await expect.poll(isSquare).toBe(true)
  await plus.scrollIntoViewIfNeeded()
  expect(await isCentred()).toBe(true)
  const before = (await boxOf(small)).width
  await page.getByRole('separator').press('ArrowLeft')
  await expect.poll(async () => (await boxOf(small)).width).toBeGreaterThan(before)
  await expect.poll(isSquare).toBe(true)

  await expect(page.getByText(ROLLING)).toHaveCount(0)
  const ground = await token(page, '--color-bg')
  const panel = await token(page, '--color-surface')
  const drawing = page.getByRole('img', { name: 'NIFTY spot' }).locator('..')
  expect([await groundOf(drawing), await groundOf(chart(page, 'NIFTY spot')), await groundOf(small)]).toEqual([ground, panel, panel])
  await page.getByRole('tab', { name: 'Basis', exact: true }).click()
  await expect(page.getByRole('region', { name: 'NIFTY ATM straddle', exact: true }).getByText(ROLLING)).toBeVisible()
})

test('a chart fits the whole day until a hand moves it, and again after a press or another place', async ({ page }) => {
  const server = await signedInWith(page)
  await opened(page, server)
  const fit = (name: string) => chart(page, name).getByRole('button', { name: 'Fit' })
  const pull = async (name: string, along: number, down: number) => {
    const { x, y, width, height } = await boxOf(page.getByRole('img', { name }))
    const [left, top] = [x + width * along, y + height / 2]
    await page.mouse.move(left, top)
    await page.mouse.down()
    await page.mouse.move(left - 40 * (1 - down), top + 40 * down, { steps: 5 })
    await page.mouse.up()
  }
  for (const name of ['NIFTY spot', 'NIFTY ATM straddle', 'NIFTY ATM IV']) {
    await expect(fit(name)).toHaveAttribute('aria-pressed', 'true')
  }
  await pull('NIFTY spot', 0.5, 0)
  await expect(fit('NIFTY spot')).toHaveAttribute('aria-pressed', 'false')
  await expect(fit('NIFTY ATM straddle')).toHaveAttribute('aria-pressed', 'true')
  await fit('NIFTY spot').click()
  await expect(fit('NIFTY spot')).toHaveAttribute('aria-pressed', 'true')
  await pull('NIFTY spot', 0.98, 1)
  await expect(fit('NIFTY spot')).toHaveAttribute('aria-pressed', 'false')
  await fit('NIFTY spot').click()
  await pull('NIFTY ATM straddle', 0.5, 0)
  await expect(fit('NIFTY ATM straddle')).toHaveAttribute('aria-pressed', 'false')
  await chart(page, 'NIFTY ATM IV').getByRole('button', { name: /^Swap/ }).click()
  await expect(fit('NIFTY ATM straddle')).toHaveAttribute('aria-pressed', 'true')
})

test('live data opens and shuts by itself with the session', async ({ page }) => {
  const server = await signedInWith(page, { ...LIVE, now_ts: at('03:26:00'), state: 'waiting', waiting_for: 'token', since_ts: null, last_price: null })
  const live = data(page).getByRole('button', { name: 'Live data' })
  await page.goto('/what-if')
  await expect(data(page).getByText('Live data opens at 09:15.')).toBeVisible()
  await expect(live).toHaveAttribute('aria-disabled', 'true')
  server.live = { ...server.live, now_ts: at('09:14:55') }
  await page.reload()
  await expect(live).toHaveAttribute('aria-disabled', 'true')
  await expect(live).toHaveAttribute('aria-disabled', 'false', { timeout: 10_000 })
  await expect(data(page).getByText('Live data opens at 09:15.')).toHaveCount(0)
})

test('a kept picture stays the one that is ranked, and a reload finds the question, the charts and the layout', async ({ page }) => {
  const server = await signedInWith(page)
  await opened(page, server)
  await playedTo(page, server, 16, '10:01')
  await expect(standing(page).getByText('Paths ranked since 09:45')).toBeVisible()
  await page.getByRole('button', { name: 'Keep this picture' }).click()
  await expect(standing(page).getByText('Paths ranked since 10:01')).toBeVisible()
  await page.getByRole('button', { name: 'Four charts' }).click()
  await page.getByRole('button', { name: 'Add a chart' }).first().click()
  const names = page.getByRole('region', { name: /^Chart \d+ of 4/ })
  await expect(names).toHaveCount(4)
  await page.reload()
  await expect(names).toHaveCount(4)
  await expect(page.getByRole('button', { name: 'Four charts' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page).toHaveURL(/minute=09(:|%3A)45.*seed=417/)
})

test('live data follows the market once a minute, ends by itself and leads to the replay', async ({ page }) => {
  const server = await signedInWith(page, LIVE)
  server.offer = { ...THE_OFFER, days: { minutes: [], seconds: [TODAY] } }
  await fromTheMenu(page, 'What if')
  await data(page).getByRole('button', { name: 'Live data' }).click()
  await expect(chart(page, 'NIFTY spot')).toBeVisible()
  await server.tell()
  await expect(chart(page, 'NIFTY spot').getByText('Live', { exact: true })).toBeVisible()
  await expect(standing(page).getByText('Tried on open days, not yet on unseen ones')).toBeVisible()
  await expect(data(page).getByText('Last price at 09:57:08, 2 seconds old, from the line.')).toBeVisible()
  await expect(data(page).getByText('2 minutes are missing: 09:31, 09:32.')).toBeVisible()
  await expect(page.getByRole('region', { name: 'The clock' })).toHaveCount(0)
  await expect(page.getByRole('button', { name: /order|buy|sell/i })).toHaveCount(0)

  const pictures = () => server.count(/\/picture\?/)
  await expect.poll(pictures).toBeGreaterThan(0)
  await page.waitForLoadState('networkidle')
  const before = pictures()
  for (const second of [10, 25, 40]) {
    server.day.second = second
    await server.tell()
  }
  const chains = () => server.count(/^GET .*\/live\/chain\?underlying=NIFTY$/)
  const followed = chains()
  await expect(chart(page, 'NIFTY spot').getByText(/^\d\d:\d\d:\d\d$/), 'the price of now is told with its second').toBeVisible()
  await expect.poll(chains, { message: 'the last candle follows the market' }).toBeGreaterThanOrEqual(followed + 2)
  expect(pictures(), 'and no path is drawn for it').toBe(before)
  await server.goOn(1)
  await expect.poll(pictures).toBe(before + 1)

  await page.reload()
  await expect(chart(page, 'NIFTY spot')).toBeVisible()
  expect(server.count(/^PUT .*\/what-if$/)).toBe(1)

  await page.getByRole('tab', { name: 'Chain', exact: true }).click()
  await expect(page.getByRole('radio', { name: 'Real', exact: true })).toBeChecked()
  await expect(page.getByRole('radio', { name: 'Live', exact: true })).toHaveCount(0)
  await expect(page.getByRole('table', { name: 'Option chain of the market now' })).toBeVisible()
  const asked = chains()
  await expect.poll(chains, { message: 'the chain moves every second' }).toBeGreaterThanOrEqual(asked + 2)
  await page.getByRole('tab', { name: 'Charts', exact: true }).click()

  server.live = CLOSED
  await expect(data(page).getByText(`This is a snapshot of ${TODAY}. The replay of this day is ready.`)).toBeVisible({ timeout: 15_000 })
  await expect(data(page).getByRole('button', { name: 'Live data' })).toHaveAttribute('aria-disabled', 'true')
  await expect(data(page).getByText('The market closed at 15:30. Live data is shut for today.')).toBeVisible()
  await expect(chart(page, 'NIFTY spot').getByText(`Snapshot of ${TODAY}`)).toBeVisible()
  await page.reload()
  await expect(chart(page, 'NIFTY spot').getByText(`Snapshot of ${TODAY}`)).toBeVisible()
  await data(page).getByRole('button', { name: 'Open the replay' }).click()
  await expect(page).toHaveURL(new RegExp(`date=${TODAY}.*source=seconds.*seed=`))
  await expect(page.getByRole('region', { name: 'The clock' })).toBeVisible()
})

for (const theme of THEMES) {
  for (const size of SIZES) {
    const place = `${size.width}-${theme}`
    test(`nothing is cut off and nothing lies over anything at ${size.width} by ${size.height}, ${theme}`, async ({ page }) => {
      test.setTimeout(90_000)
      await page.setViewportSize(size)
      const server = await signedInWith(page)
      await wears(page, theme)
      await page.goto('/what-if')
      const day = page.getByRole('combobox', { name: 'Day' })
      await day.selectOption(EXPIRY_DAY)
      await expect(day).toHaveValue(EXPIRY_DAY)
      expect(await tooNarrowBy(day), 'the box holds an expiry day whole').toBeLessThanOrEqual(0)
      await looksRight(page, `question-${place}`)
      await opened(page, server)
      await playedTo(page, server, 16, '10:01')
      for (const [name, title] of TABS) {
        await page.getByRole('tab', { name, exact: true }).click()
        await expect(page.getByRole('tabpanel', { name: title })).toBeVisible()
        await looksRight(page, `${name.toLowerCase()}-${place}`)
      }
      server.live = LIVE
      await page.goto('/what-if?data=live&underlying=NIFTY')
      await expect(chart(page, 'NIFTY spot')).toBeVisible()
      await playedTo(page, server, 16, '10:13')
      await looksRight(page, `live-${place}`)
      server.live = FROM_THE_FILE
      await expect(data(page).getByText('6 settings are missing.')).toBeVisible({ timeout: 15_000 })
      expect(await remsHigh(data(page)), 'the live line stays two lines high').toBeLessThanOrEqual(TWO_LINES_REM)
      await looksRight(page, `file-${place}`)
      await data(page).getByRole('button', { name: 'Which?' }).click()
      await expect(data(page).getByText('SSP_LIVE_TOKEN_URL is missing')).toBeVisible()
      await looksRight(page, `file-which-${place}`)
      server.live = CLOSED
      await expect(data(page).getByRole('button', { name: 'Open the replay' })).toBeVisible({ timeout: 15_000 })
      await looksRight(page, `closed-${place}`)
    })
  }
}
