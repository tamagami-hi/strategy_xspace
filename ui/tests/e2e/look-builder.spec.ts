import { type Locator, type Page, expect, test } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { menu, signedInAsAdmin } from './support'

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/builder/shots/', import.meta.url))
const SIZE = { width: 1280, height: 800 }
const NAME = 'the restyled straddle'
const THEMES = {
  dark: { page: 'rgb(11, 14, 17)', panel: 'rgb(18, 22, 27)' },
  light: { page: 'rgb(244, 246, 248)', panel: 'rgb(255, 255, 255)' },
} as const
type Theme = keyof typeof THEMES
const SECTIONS = ['Basics and instrument', 'Timing', 'Entry', 'Legs', 'Exits and risk', 'Filters', 'Parameters', 'Execution']
const PANEL_CORNERS = [12, 14] as const

function style(target: Locator) {
  return target.evaluate((element) => {
    const css = getComputedStyle(element)
    return { radius: parseFloat(css.borderTopLeftRadius), background: css.backgroundColor, font: css.fontFamily }
  })
}

async function expectPanel(target: Locator, theme: Theme) {
  const shown = await style(target)
  expect(shown.radius).toBeGreaterThanOrEqual(PANEL_CORNERS[0])
  expect(shown.radius).toBeLessThanOrEqual(PANEL_CORNERS[1])
  expect(shown.background).toBe(THEMES[theme].panel)
}

async function expectFont(target: Locator, family: RegExp) {
  expect((await style(target)).font).toMatch(family)
}

async function expectTheLook(page: Page, theme: Theme, shot: string) {
  await page.evaluate(() => document.fonts.ready)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe(THEMES[theme].page)
  const text = (await page.getByRole('main').innerText()).trim()
  expect(text.length, `${shot} has an empty main`).toBeGreaterThan(0)
  expect(text, shot).not.toMatch(/something went wrong|not found/i)
  expect(await page.evaluate(() => document.documentElement.scrollWidth), `${shot} scrolls sideways`).toBeLessThanOrEqual(SIZE.width)
  await page.screenshot({ path: `${SHOTS}${shot}-${theme}.png`, fullPage: true, animations: 'disabled' })
}

async function openTheStrategy(page: Page) {
  await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
  await page.getByRole('link', { name: NAME, exact: true }).click()
  await expect(page.getByRole('heading', { level: 1, name: NAME })).toBeVisible()
}

async function signedInIn(page: Page, theme: Theme) {
  await page.setViewportSize(SIZE)
  await signedInAsAdmin(page)
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
}

test('a strategy to restyle is saved', async ({ page }) => {
  await signedInAsAdmin(page)
  await menu(page).getByRole('link', { name: 'New strategy' }).click()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(NAME)
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${NAME}, version 1` })).toBeVisible()
  await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
  await expect(page.getByRole('link', { name: NAME, exact: true })).toBeVisible()
})

for (const theme of ['dark', 'light'] as const) {
  test(`the strategies list is in UI-2's ${theme} look at 1280 wide`, async ({ page }) => {
    await signedInIn(page, theme)
    await menu(page).getByRole('link', { name: 'Strategies', exact: true }).click()
    await expect(page.getByRole('link', { name: NAME, exact: true })).toBeVisible()
    await expectTheLook(page, theme, 'strategies')
    const list = page.getByRole('table', { name: 'Strategies' })
    await expectPanel(list.locator('xpath=../..'), theme)
    await expectFont(list.getByRole('row', { name: new RegExp(NAME) }).getByRole('cell').nth(2), /^"IBM Plex Mono"/)
  })

  test(`the builder is in UI-2's ${theme} look at 1280 wide`, async ({ page }) => {
    await signedInIn(page, theme)
    await menu(page).getByRole('link', { name: 'New strategy' }).click()
    await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
    await page.getByRole('radio', { name: 'NIFTY' }).check()
    await expect(page.getByRole('navigation', { name: 'Sections' })).toBeVisible()
    await expect(page.getByRole('table', { name: 'What can be backtested' })).toBeVisible()
    await expectTheLook(page, theme, 'builder')
    for (const name of SECTIONS) {
      const section = page.getByRole('group', { name, exact: true })
      await expectPanel(section, theme)
      await expectFont(section.getByRole('heading', { name, exact: true }), /^"Space Grotesk"/)
    }
    await expectPanel(page.getByRole('complementary', { name: 'Summary' }), theme)
    await expectFont(page.getByRole('group', { name: 'Leg 1' }).getByLabel('Lots'), /^"IBM Plex Mono"/)
    await expectFont(page.getByLabel('Slippage, % of premium'), /^"IBM Plex Mono"/)
  })

  test(`a strategy's page is in UI-2's ${theme} look at 1280 wide`, async ({ page }) => {
    await signedInIn(page, theme)
    await openTheStrategy(page)
    await expect(page.getByText(/^Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY/)).toBeVisible()
    await expectTheLook(page, theme, 'strategy')
    const definition = page.getByRole('region', { name: 'Version 1' })
    await expectPanel(definition, theme)
    await expectFont(definition.getByRole('heading', { name: 'Version 1' }), /^"Space Grotesk"/)
    for (const [tab, shot] of [
      ['Versions', 'strategy-versions'],
      ['Runs', 'strategy-runs'],
      ['Hold-out', 'strategy-holdout'],
      ['Sharing', 'strategy-sharing'],
    ] as const) {
      await page.getByRole('tab', { name: tab }).click()
      await expect(page.getByRole('tabpanel')).not.toBeEmpty()
      await expectTheLook(page, theme, shot)
    }
    await expectPanel(page.getByRole('group', { name: 'Give a copy' }), theme)
  })

  test(`a strategy's version opened to edit is in UI-2's ${theme} look at 1280 wide`, async ({ page }) => {
    await signedInIn(page, theme)
    await openTheStrategy(page)
    await page.getByRole('combobox', { name: 'Version shown' }).selectOption('1')
    await expect(page).toHaveURL(/\/v\/1$/)
    await page.getByRole('button', { name: 'Edit as version 2' }).click()
    await expect(page.getByRole('navigation', { name: 'Sections' })).toBeVisible()
    await expectTheLook(page, theme, 'strategy-edit')
    await expectPanel(page.getByRole('group', { name: 'Legs', exact: true }), theme)
  })
}
