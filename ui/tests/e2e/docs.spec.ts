import { fileURLToPath } from 'node:url'
import { type Locator, type Page, expect, test } from '@playwright/test'
import { ADMIN, menu, signOut, signedInAsAdmin } from './support'

const SIZE = { width: 1280, height: 800 } as const
const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/docspage/shots/', import.meta.url))
const THEMES = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const
const WORKED_EXAMPLE = 'sweeps-worked-example-from-a-sweep-to-a-hold-out'
const RUN_SETTINGS = 'strategies-run-settings'
const PREFACE =
  'StrategySpace docs, seven manuals in full: Getting started with StrategySpace (getting-started.md); Writing a strategy: the document (strategies.md); The expression language (expressions.md); Parameters, sweeps and telling a real edge from a lucky one (sweeps.md); Trading a day by hand: the option simulator (simulator.md); What if: the ways the rest of a day could go (what-if.md); Connect Claude (claude.md).'
const COPIED = /^Copied all seven manuals, ([\d,]+) characters$/
const ERROR_PAGE = /something went wrong|not found/i

type Theme = keyof typeof THEMES

function contents(page: Page) {
  return page.getByRole('navigation', { name: 'Contents' })
}

async function topOfTheReadingArea(page: Page) {
  return page.evaluate(() => document.querySelector('header')?.getBoundingClientRect().bottom ?? 0)
}

async function landsOn(page: Page, id: string) {
  const heading = page.locator(`[id="${id}"]`)
  await expect(heading).toBeFocused()
  await expect(heading).toBeInViewport()
  const below = await topOfTheReadingArea(page)
  await expect(async () => {
    const box = await heading.boundingBox()
    expect(box?.y ?? -1, `${id} sits below the top bar`).toBeGreaterThanOrEqual(below)
  }).toPass({ timeout: 5_000 })
  expect(new URL(page.url()).pathname).toBe('/docs')
}

async function readsTheManuals(page: Page) {
  await expect(page.getByRole('heading', { level: 1, name: 'Docs' })).toBeVisible()
  await expect(page.getByRole('heading', { level: 2 }).filter({ hasText: 'Getting started with StrategySpace' })).toBeVisible()
  const sections = await page.locator('main section :is(h2, h3)').count()
  expect(sections).toBeGreaterThan(3)
  await expect(contents(page).getByRole('link')).toHaveCount(sections)
  await expect(page.getByRole('alert')).toHaveCount(0)
}

async function jumpsAround(page: Page) {
  await contents(page).getByRole('link', { name: 'Worked example: from a sweep to a hold-out' }).click()
  await landsOn(page, WORKED_EXAMPLE)
  expect(new URL(page.url()).hash).toBe(`#${WORKED_EXAMPLE}`)
  const between: Locator = page.locator(`section[aria-labelledby="sweeps"] a[href="#${RUN_SETTINGS}"]`).first()
  await between.click()
  await landsOn(page, RUN_SETTINGS)
  await expect(page.locator('main a[href*=".md"]')).toHaveCount(0)
}

async function looksRight(page: Page, theme: Theme, name: string) {
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
  await readsTheManuals(page)
  const outsideTables = await page.locator('main').evaluate((element) => {
    const copy = element.cloneNode(true) as HTMLElement
    copy.querySelectorAll('table').forEach((table) => table.remove())
    return copy.textContent ?? ''
  })
  expect(outsideTables, name).not.toMatch(ERROR_PAGE)
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), name).toBe(THEMES[theme])
  expect(await page.evaluate(() => document.documentElement.scrollWidth), `${name} scrolls sideways`).toBeLessThanOrEqual(SIZE.width)
  const fonts = await page.evaluate(() => ({
    title: getComputedStyle(document.querySelector('h1') as Element).fontFamily,
    code: getComputedStyle(document.querySelector('main pre code') as Element).fontFamily,
  }))
  expect(fonts.title).toMatch(/^"Space Grotesk"/)
  expect(fonts.code).toMatch(/^"IBM Plex Mono"/)
  await page.screenshot({ path: `${SHOTS}${name}-${theme}.png` })
}

test('a visitor with no app session reads the docs from the sign-in page and jumps within them', async ({ page }) => {
  await page.setViewportSize(SIZE)
  await page.goto('/login')
  await page.getByRole('link', { name: 'Read the docs' }).click()
  await expect(page).toHaveURL(/\/docs$/)
  await readsTheManuals(page)
  await expect(menu(page)).toHaveCount(0)
  const visitor = page.getByText(/reading without signing in/)
  await expect(visitor.getByRole('link', { name: 'Sign in' })).toHaveAttribute('href', '/login')
  await jumpsAround(page)
})

test('a deep link lands on its heading, for a visitor and in the shell', async ({ page }) => {
  await page.setViewportSize(SIZE)
  await page.goto(`/docs#${WORKED_EXAMPLE}`)
  await landsOn(page, WORKED_EXAMPLE)
  await signedInAsAdmin(page)
  await page.goto(`/docs#${RUN_SETTINGS}`)
  await expect(menu(page)).toBeVisible()
  await landsOn(page, RUN_SETTINGS)
})

test('a signed-in user opens the docs from the menu, inside the shell, and jumps below the top bar', async ({ page }) => {
  await page.setViewportSize(SIZE)
  await signedInAsAdmin(page)
  await menu(page).getByRole('link', { name: 'Docs', exact: true }).click()
  await expect(page).toHaveURL(/\/docs$/)
  await expect(menu(page).getByRole('link', { name: 'Docs', exact: true })).toHaveAttribute('aria-current', 'page')
  await readsTheManuals(page)
  await expect(page.getByText(/reading without signing in/)).toHaveCount(0)
  await jumpsAround(page)
})

test('Copy all puts the seven manuals on the clipboard whole and says how much', async ({ browser }) => {
  const context = await browser.newContext({ viewport: SIZE, permissions: ['clipboard-read', 'clipboard-write'] })
  const page = await context.newPage()
  await page.goto('/docs')
  const button = page.getByRole('button', { name: /^(Copy all|Copied)$/ })
  await expect(button).toHaveText('Copy all')
  await button.click()
  const status = page.getByRole('status')
  await expect(status).toHaveText(COPIED)
  await expect(button).toHaveText('Copied')
  const copied = await page.evaluate(() => navigator.clipboard.readText())
  const told = Number((COPIED.exec((await status.textContent()) ?? '')?.[1] ?? '').replaceAll(',', ''))
  expect([...copied].length).toBe(told)
  expect(copied.split('\n')[0]).toBe(PREFACE)
  expect(copied).toContain('\n\n# Getting started with StrategySpace\n')
  expect(copied).toContain('\n\n---\n\n# Writing a strategy: the document\n')
  expect(copied).toContain('\n\n---\n\n# The expression language\n')
  expect(copied).toContain('\n\n---\n\n# Parameters, sweeps and telling a real edge from a lucky one\n')
  expect(copied).toContain('\n\n---\n\n# Trading a day by hand: the option simulator\n')
  expect(copied).toContain('\n\n---\n\n# What if: the ways the rest of a day could go\n')
  expect(copied).toContain('\n\n---\n\n# Connect Claude\n')
  expect(copied.split('\n---\n')).toHaveLength(6)
  await expect(button).toHaveText('Copy all')
  await context.close()
})

for (const theme of Object.keys(THEMES) as Theme[]) {
  test(`the docs wear the ${theme} theme at 1280 wide, in the shell and for a visitor`, async ({ page }) => {
    await page.setViewportSize(SIZE)
    await signedInAsAdmin(page)
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    await page.goto('/docs')
    await looksRight(page, theme, 'docs-shell')
    await page.goto(`/docs#${WORKED_EXAMPLE}`)
    await landsOn(page, WORKED_EXAMPLE)
    await page.screenshot({ path: `${SHOTS}docs-worked-example-${theme}.png` })
    await signOut(page, ADMIN.username)
    await expect(page.getByText(/reading without signing in/)).toBeVisible()
    await expect(page).toHaveURL(new RegExp(`/docs#${WORKED_EXAMPLE}$`))
    await expect(menu(page)).toHaveCount(0)
    await page.goto('/docs')
    await looksRight(page, theme, 'docs-visitor')
  })
}
