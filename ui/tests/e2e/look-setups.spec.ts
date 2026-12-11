import { type Locator, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { csrfOf, fromTheMenu, signedInAsAdmin, tokenRadius, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/setups/shots/', import.meta.url))
const VIEWPORT = { width: 1280, height: 800 }
const PAGE_COLOURS = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const
const THEMES = ['dark', 'light'] as const
const MONO = /^"IBM Plex Mono"/
const DISPLAY = /^"Space Grotesk"/
const STRATEGY = 'the looked-at straddle'
const LATE_PLAN = 'the late plan'
const PLAN_STARTS = '2026-10-22'
const LATE_LABEL = `${LATE_PLAN}, index_option, from ${PLAN_STARTS}`

type Theme = (typeof THEMES)[number]

const made = { strategy: '' }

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

function holderOf(radio: Locator, holder: 'div' | 'label') {
  return radio.locator(`xpath=ancestor::${holder}[1]`)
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
  await expect(async () => expect(((await main.innerText()) ?? '').trim().length).toBeGreaterThan(0)).toPass()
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

async function chosenLooks(page: Page, radio: Locator, holder: 'div' | 'label') {
  await expect(radio).toBeChecked()
  const card = holderOf(radio, holder)
  expect(await style(card, 'border-top-color')).toBe(await token(page, '--color-accent'))
  expect(await style(card, 'background-color')).toBe(await token(page, '--color-accent-tint'))
}

async function warningLooks(page: Page, note: Locator) {
  expect(await style(note, 'border-top-color')).toBe(await token(page, '--color-warning-border'))
  expect(await style(note, 'background-color')).toBe(await token(page, '--color-warning-tint'))
  await expect(note.locator('svg')).toHaveCount(1)
}

test.beforeEach(async ({ page }) => {
  await page.setViewportSize(VIEWPORT)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})

test('the look journey saves its strategy and its late plan', async ({ page }) => {
  await signedInAsAdmin(page)
  await enterTheLatePlan(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(STRATEGY)
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${STRATEGY}, version 1` })).toBeVisible()
  made.strategy = new URL(page.url()).searchParams.get('strategy') ?? ''
  expect(made.strategy).not.toBe('')
})

test('run setup is in the new look in both themes at 1280 wide', async ({ page }) => {
  await signedInAsAdmin(page)
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await page.goto('/runs/new')
    await expect(page.getByRole('combobox', { name: 'Strategy' })).toBeVisible()
    await looked(page, 'run-picker', theme)

    await page.goto(`/runs/new?strategy=${made.strategy}&version=1`)
    await expect(page.getByRole('heading', { name: `Run ${STRATEGY}, version 1` })).toBeVisible()
    await page.getByLabel('From', { exact: true }).fill('2026-10-19')
    await page.getByLabel('To', { exact: true }).fill('2026-10-28')
    await page.getByRole('combobox', { name: 'Brokerage plan' }).selectOption({ label: LATE_LABEL })
    const note = page.getByRole('note').filter({ hasText: LATE_PLAN })
    await expect(note).toBeVisible()
    await panelLooks(page, page.getByRole('group', { name: 'The range' }))
    expect(await style(page.getByRole('group', { name: 'The run' }).locator('h2'), 'font-family')).toMatch(DISPLAY)
    expect(await style(page.getByLabel('From', { exact: true }), 'font-family')).toMatch(MONO)
    expect(await style(page.getByLabel('Capital, ₹'), 'font-family')).toMatch(MONO)
    await chosenLooks(page, page.getByRole('radio', { name: "next second's bid or ask" }), 'div')
    await chosenLooks(page, page.getByRole('radio', { name: 'per second' }), 'label')
    await warningLooks(page, note)
    const index = page.getByRole('navigation', { name: 'Sections' })
    expect(await style(index.locator('[aria-current]'), 'color')).toBe(await token(page, '--color-accent'))
    await expect(page.getByRole('button', { name: 'Start' })).toBeEnabled()
    await looked(page, 'run-setup', theme)
  }
})

test('sweep setup is in the new look in both themes at 1280 wide', async ({ page }) => {
  await signedInAsAdmin(page)
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await page.goto('/sweeps/new')
    await expect(page.getByRole('combobox', { name: 'Strategy' })).toBeVisible()
    await looked(page, 'sweep-picker', theme)

    await page.goto(`/sweeps/new?strategy=${made.strategy}&version=1`)
    await expect(page.getByRole('heading', { name: `Sweep ${STRATEGY}, version 1` })).toBeVisible()
    await panelLooks(page, page.getByRole('group', { name: 'The search' }))
    expect(await style(page.getByRole('status', { name: 'Trial count' }), 'font-family')).toMatch(MONO)
    await warningLooks(page, page.getByRole('note').filter({ hasText: 'lifetime' }))
    await chosenLooks(page, page.getByRole('radio', { name: 'grid' }), 'label')
    await looked(page, 'sweep-setup', theme)
  }
})

test('the hold-out form is in the new look in both themes at 1280 wide, locked and to spend', async ({ page }) => {
  await signedInAsAdmin(page)
  const holdout = page.getByRole('group', { name: 'Hold-out' })
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await page.goto(`/strategies/${made.strategy}`)
    await page.getByRole('tab', { name: 'Hold-out' }).click()
    await expect(holdout.getByRole('button', { name: 'Lock a hold-out' })).toBeVisible()
    await panelLooks(page, holdout)
    expect(await style(holdout.getByLabel('Hold-out from'), 'font-family')).toMatch(MONO)
    await looked(page, 'holdout-lock', theme)
  }
  await holdout.getByLabel('Hold-out from').fill('2026-10-27')
  await holdout.getByLabel('Hold-out to').fill('2026-10-28')
  await holdout.getByRole('button', { name: 'Lock a hold-out' }).click()
  await holdout.getByRole('button', { name: 'Yes, lock it' }).click()
  await expect(holdout.getByText(/^Locked: 2026-10-27 to 2026-10-28/)).toBeVisible()
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await page.goto(`/strategies/${made.strategy}`)
    await page.getByRole('tab', { name: 'Hold-out' }).click()
    await expect(holdout.getByRole('button', { name: 'Spend the hold-out' })).toBeVisible()
    await chosenLooks(page, holdout.getByRole('radio', { name: "next second's bid or ask" }), 'label')
    expect(await style(holdout.getByLabel('Fill delay, seconds'), 'font-family')).toMatch(MONO)
    await looked(page, 'holdout-spend', theme)
  }
})
