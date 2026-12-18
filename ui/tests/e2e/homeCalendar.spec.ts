import { type Locator, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { signedInAsAdmin } from './support'

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/homecal/shots/', import.meta.url))
const VIEWPORT = { width: 1280, height: 800 }
const THEMES = ['dark', 'light'] as const
const NO_FILE = 'no file (a holiday or not saved)'
const LEGEND = ['Data', 'Seconds', 'Minutes', 'Axis untrusted', 'In the replay store', 'Expiry day', 'No file (a holiday or not saved)']

type Theme = (typeof THEMES)[number]

async function inTheme(page: Page, theme: Theme) {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
}

function token(page: Page, name: string) {
  return page.evaluate((variable) => {
    const probe = document.createElement('span')
    probe.style.color = `var(${variable})`
    document.body.append(probe)
    const found = getComputedStyle(probe).color
    probe.remove()
    return found
  }, name)
}

function styleOf(element: Locator, property: string) {
  return element.evaluate((node, name) => getComputedStyle(node).getPropertyValue(name), property)
}

function swatchOf(box: Locator, name: string) {
  return box.getByRole('list', { name: 'Legend' }).getByRole('listitem').filter({ hasText: `${name}:` }).locator('span').first()
}

async function theCalendar(page: Page) {
  await page.setViewportSize(VIEWPORT)
  await signedInAsAdmin(page)
  const box = page.getByRole('region', { name: 'Data calendar' })
  await expect(box.getByRole('table', { name: 'October 2026' })).toBeVisible()
  return box
}

for (const theme of THEMES) {
  test(`in the ${theme} theme at 1280 wide the home's data calendar says each fixture day in words and colour`, async ({ page }) => {
    const box = await theCalendar(page)
    await inTheme(page, theme)
    await expect(box.getByRole('combobox', { name: 'Underlying' })).toHaveValue('NIFTY')
    await expect(box.getByRole('button', { name: 'Previous month' })).toBeEnabled()
    await expect(box.getByRole('button', { name: 'Next month' })).toBeDisabled()
    const october = box.getByRole('table', { name: 'October 2026' })
    for (const date of ['2026-10-19', '2026-10-21', '2026-10-22', '2026-10-23', '2026-10-26', '2026-10-28']) {
      await expect(october.getByRole('link', { name: `${date}: data, seconds. Replay NIFTY on this day`, exact: true })).toBeVisible()
    }
    const expiry = october.getByRole('link', { name: '2026-10-20: data, seconds, expiry day. Replay NIFTY on this day', exact: true })
    await expect(expiry).toBeVisible()
    const mark = expiry.getByTitle('Expiry day')
    await expect(mark).toBeVisible()
    expect(await styleOf(mark, 'color')).toBe(await token(page, '--color-expiry'))
    const missing = october.getByRole('cell', { name: `2026-10-27: ${NO_FILE}`, exact: true })
    await expect(missing).toHaveText('27')
    await expect(october.getByRole('cell', { name: '2026-10-24: weekend', exact: true })).toHaveText('24')
    const minutes = october.getByRole('link', { name: '2026-10-29: data, minutes. Replay NIFTY on this day', exact: true })
    await expect(minutes).toBeVisible()
    await expect(minutes.getByText('m', { exact: true })).toBeVisible()
    await expect(october.getByRole('cell', { name: '2026-10-30: outside the archive', exact: true })).toHaveText('30')
    await expect(october.getByRole('cell', { name: `2026-10-16: ${NO_FILE}`, exact: true })).toHaveText('16')
    const held = october.getByRole('cell', { name: '2026-10-19: data, seconds. Replay NIFTY on this day', exact: true })
    expect(await styleOf(held, 'background-color')).toBe(await token(page, '--color-gain-tint'))
    expect(await styleOf(held, 'color')).toBe(await token(page, '--color-gain'))
    expect(await styleOf(missing, 'border-top-style')).toBe('dashed')
    expect(await styleOf(swatchOf(box, 'Axis untrusted'), 'background-color')).toBe(await token(page, '--color-warning-tint'))
    expect(await styleOf(swatchOf(box, 'Axis untrusted'), 'color')).toBe(await token(page, '--color-warning'))
    await expect(box.getByRole('list', { name: 'Legend' }).getByRole('listitem').locator('strong')).toHaveText(LEGEND)
    const grid = await october.boundingBox()
    const legend = await box.getByRole('list', { name: 'Legend' }).boundingBox()
    expect(legend?.x ?? 0, 'the legend sits beside the month').toBeGreaterThanOrEqual((grid?.x ?? 0) + (grid?.width ?? 0))
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(VIEWPORT.width)
    mkdirSync(SHOTS, { recursive: true })
    await box.screenshot({ path: `${SHOTS}data-calendar-${theme}.png` })
  })
}

test('from the keyboard, a day with data opens its replay for the underlying', async ({ page }) => {
  const box = await theCalendar(page)
  await box.getByRole('combobox', { name: 'Underlying' }).focus()
  await page.keyboard.press('Tab')
  await expect(box.getByRole('button', { name: 'Previous month' })).toBeFocused()
  await page.keyboard.press('Tab')
  const first = box.getByRole('link', { name: '2026-10-19: data, seconds. Replay NIFTY on this day', exact: true })
  await expect(first).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/\/replay\?date=2026-10-19&underlying=NIFTY$/)
  const form = page.getByRole('form', { name: 'Open a day' })
  await expect(form.getByRole('combobox', { name: /^Underlying/ })).toHaveValue('NIFTY')
  await expect(form.getByRole('combobox', { name: /^Day/ })).toHaveValue('2026-10-19')
})

test('an index only the minute candles hold is offered, marked minutes only, and its day opens in the replay', async ({ page }) => {
  const box = await theCalendar(page)
  const underlying = box.getByRole('combobox', { name: 'Underlying' })
  await expect(underlying.getByRole('option', { name: 'SENSEX, minutes only' })).toBeAttached()
  await underlying.selectOption('SENSEX')
  const march = box.getByRole('table', { name: 'March 2024' })
  const day = march.getByRole('link', { name: '2024-03-28: data, minutes. Replay SENSEX on this day', exact: true })
  await expect(day).toBeVisible()
  await day.click()
  await expect(page).toHaveURL(/\/replay\?date=2024-03-28&underlying=SENSEX$/)
  const form = page.getByRole('form', { name: 'Open a day' })
  await expect(form.getByRole('combobox', { name: /^Underlying/ })).toHaveValue('SENSEX')
  await expect(form.getByRole('combobox', { name: /^Day/ })).toHaveValue('2024-03-28')
})
