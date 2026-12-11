import { type Locator, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { closeTheSessionToday, csrfOf, fromTheMenu, signedInAsAdmin, tokenRadius, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/replayplan/shots/', import.meta.url))
const VIEWPORT = { width: 1280, height: 800 }
const PAGE_COLOURS = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const
const THEMES = ['dark', 'light'] as const
const MONO = /^"IBM Plex Mono"/
const DISPLAY = /^"Space Grotesk"/
const DAY = '2026-10-28'
const STRATEGY = 'the looked-at replay'
const LATE_PLAN = 'the replay look plan'
const PLAN_STARTS = '2026-10-29'
const LATE_LABEL = `${LATE_PLAN}, index_option, from ${PLAN_STARTS}`

type Theme = (typeof THEMES)[number]

async function enterTheLatePlan(page: Page) {
  const plans = (await (await patiently(() => page.request.get('/api/v1/brokerage-plans'))).json()) as { items: { name: string }[] }
  if (plans.items.some((row) => row.name === LATE_PLAN)) {
    return
  }
  const entered = await patiently(async () => page.request.post('/api/v1/admin/brokerage-plans', {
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
  }))
  expect(entered.status()).toBe(201)
}

function token(page: Page, name: string) {
  return page.evaluate((variable) => {
    const probe = document.createElement('span')
    probe.style.color = `var(${variable})`
    document.body.append(probe)
    const colour = getComputedStyle(probe).color
    probe.remove()
    return colour
  }, name)
}

function style(locator: Locator, property: string) {
  return locator.evaluate((element, name) => getComputedStyle(element).getPropertyValue(name), property)
}

async function inTheme(page: Page, theme: Theme) {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
}

async function looked(page: Page, name: string, theme: Theme) {
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe(PAGE_COLOURS[theme])
  const main = page.locator('main')
  await expect(main).toBeVisible()
  expect(((await main.innerText()) ?? '').trim().length).toBeGreaterThan(0)
  expect(await main.innerText()).not.toMatch(/something went wrong|not found/i)
  await expect(page.getByRole('alert')).toHaveCount(0)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
  await page.evaluate(() => document.fonts.ready)
  mkdirSync(SHOTS, { recursive: true })
  const height = await page.evaluate(() => document.documentElement.scrollHeight)
  await page.setViewportSize({ width: VIEWPORT.width, height: Math.max(height, VIEWPORT.height) })
  await page.screenshot({ path: `${SHOTS}${name}-${theme}.png` })
  await page.setViewportSize(VIEWPORT)
}

async function panelLooks(page: Page, panel: Locator) {
  expect(await style(panel, 'border-top-left-radius')).toBe(await tokenRadius(page, '--radius-panel'))
  expect(await style(panel, 'background-color')).toBe(await token(page, '--color-surface'))
}

async function toneLooks(page: Page, figure: Locator) {
  const tone = await figure.getAttribute('data-tone')
  expect(['gain', 'loss']).toContain(tone)
  expect(await style(figure, 'color')).toBe(await token(page, `--color-${tone}`))
}

test.beforeEach(async ({ page }) => {
  await page.setViewportSize(VIEWPORT)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})

test('the look journey saves its strategy and its late plan', async ({ page }) => {
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await enterTheLatePlan(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(STRATEGY)
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${STRATEGY}, version 1` })).toBeVisible()
})

test('the replay picker and viewer are in the new look in both themes at 1280 wide', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
    await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${STRATEGY} (NIFTY)` })
    const plan = page.getByRole('combobox', { name: 'Brokerage plan' })
    await plan.selectOption({ label: LATE_LABEL })
    await expect(page.getByRole('note').filter({ hasText: LATE_PLAN })).toBeVisible()
    const form = page.getByRole('form', { name: 'Open a day' })
    await panelLooks(page, form.locator('xpath=..'))
    expect(await style(page.getByRole('heading', { name: 'Replay', level: 1 }), 'font-family')).toMatch(DISPLAY)
    expect(await style(page.getByLabel('Capital, ₹'), 'font-family')).toMatch(MONO)
    await looked(page, 'replay-picker', theme)

    await plan.selectOption({ label: 'none (excl. brokerage)' })
    await page.getByRole('button', { name: 'Watch the day' }).click()
    const clock = page.getByRole('timer', { name: 'Replay clock' })
    await expect(clock).toBeVisible()
    expect(await style(clock, 'font-family')).toMatch(DISPLAY)
    const chart = page.getByRole('region', { name: 'Chart 1' })
    await panelLooks(page, chart)
    const chosen = chart.getByRole('group', { name: 'Timeframe' }).getByRole('button', { name: '1m', exact: true })
    await expect(chosen).toHaveAttribute('aria-pressed', 'true')
    expect(await style(chosen, 'background-color')).toBe(await token(page, '--color-accent-tint'))
    expect(await style(chart.getByText('NIFTY spot').locator('xpath=ancestor::p[1]'), 'font-family')).toMatch(MONO)
    const positions = page.getByRole('region', { name: 'Positions and P&L' })
    await panelLooks(page, positions)
    expect(await style(positions.getByRole('heading', { name: 'Positions and P&L' }), 'font-family')).toMatch(DISPLAY)
    await page.getByRole('button', { name: 'Step one second' }).click()
    await page.getByRole('slider', { name: 'Seek' }).focus()
    await page.keyboard.press('End')
    const ended = page.getByRole('status', { name: 'End of the day' })
    await expect(ended).toBeVisible({ timeout: 30_000 })
    await panelLooks(page, ended)
    await toneLooks(page, ended.getByRole('group', { name: 'Net P&L' }).locator('[data-tone]'))
    const closed = positions.getByRole('list', { name: 'Closed positions' }).getByRole('listitem').first()
    await toneLooks(page, closed.locator('[data-tone]'))
    await looked(page, 'replay-viewer', theme)
  }
})
