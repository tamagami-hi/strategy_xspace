import { fileURLToPath } from 'node:url'
import { type Page, expect, test } from '@playwright/test'
import { ADMIN, signOut, signedInAsAdmin, patiently } from './support'

const SIZE = { width: 1280, height: 800 } as const
const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/adminlook/shots/', import.meta.url))
const THEMES = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const
const PANEL_CORNERS_REM = { least: 0.75, most: 0.875 } as const
const PANEL_TALLER_THAN_REM = 3
const ERROR_PAGE = /something went wrong|not found/i
const PAGES = [
  ['users', '/admin/users'],
  ['usage', '/admin/usage'],
  ['audit', '/admin/audit'],
  ['market', '/admin/market'],
  ['lot-days', '/admin/lot-days'],
  ['storage', '/admin/storage'],
  ['holidays', '/admin/holidays'],
  ['special-sessions', '/admin/special-sessions'],
  ['events', '/admin/events'],
  ['lots', '/admin/costs'],
  ['splits', '/admin/costs/splits'],
  ['charges', '/admin/costs/charges'],
  ['sessions', '/admin/costs/sessions'],
  ['plans', '/admin/costs/plans'],
  ['rates', '/admin/rates'],
  ['all-jobs', '/admin/jobs'],
  ['settings', '/admin/settings'],
  ['health', '/admin/health'],
  ['jobs', '/jobs'],
  ['change-password', '/change-password'],
] as const

type Theme = keyof typeof THEMES

async function adminId(page: Page) {
  const listed = (await (await patiently(() => page.request.get('/api/v1/admin/users'))).json()) as {
    items: { id: string; username: string }[]
  }
  const own = listed.items.find((account) => account.username === ADMIN.username)
  expect(own, 'the admin is listed').toBeDefined()
  return (own as { id: string }).id
}

function lookOf(page: Page) {
  return page.evaluate(
    ({ least, most, taller }) => {
      const probe = document.createElement('div')
      probe.style.background = 'var(--color-surface)'
      document.body.append(probe)
      const surface = getComputedStyle(probe).backgroundColor
      probe.remove()
      const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
      const main = document.querySelector('main') as HTMLElement
      const panels = [...main.querySelectorAll<HTMLElement>('*')].filter((each) => {
        const style = getComputedStyle(each)
        return (
          style.backgroundColor === surface &&
          Number.parseFloat(style.borderTopWidth) > 0 &&
          each.getBoundingClientRect().height > taller * rem
        )
      })
      const corners = panels
        .map((each) => Number.parseFloat(getComputedStyle(each).borderTopLeftRadius) / rem)
        .filter((corner) => corner < least || corner > most)
      const figures = [...main.querySelectorAll<HTMLElement>('td')]
        .filter((cell) => /\d/.test(cell.textContent ?? ''))
        .map((cell) => getComputedStyle(cell).fontFamily)
        .filter((family) => !family.startsWith('"IBM Plex Mono"'))
      const title = getComputedStyle(document.querySelector('h1') as Element).fontFamily
      return { panels: panels.length, corners, figures, title }
    },
    { ...PANEL_CORNERS_REM, taller: PANEL_TALLER_THAN_REM },
  )
}

async function looksRight(page: Page, theme: Theme, name: string) {
  await expect(page.locator('html'), name).toHaveAttribute('data-theme', theme)
  const main = page.locator('main')
  await expect(main, name).toBeVisible()
  await expect(async () => {
    expect(((await main.innerText()) ?? '').trim().length, `${name} has an empty main`).toBeGreaterThan(0)
  }).toPass({ timeout: 10_000 })
  await page.waitForLoadState('networkidle')
  const outsideTables = await main.evaluate((element) => {
    const copy = element.cloneNode(true) as HTMLElement
    copy.querySelectorAll('table').forEach((table) => table.remove())
    return copy.textContent ?? ''
  })
  expect(outsideTables, name).not.toMatch(ERROR_PAGE)
  await expect(page.getByRole('alert'), name).toHaveCount(0)
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), name).toBe(THEMES[theme])
  expect(await page.evaluate(() => document.documentElement.scrollWidth), `${name} scrolls sideways`).toBeLessThanOrEqual(
    SIZE.width,
  )
  const look = await lookOf(page)
  expect(look.panels, `${name} has a panel`).toBeGreaterThan(0)
  expect(look.corners, `${name}'s panels have 0.75 to 0.875 rem corners`).toEqual([])
  expect(look.figures, `${name}'s figures are set in IBM Plex Mono`).toEqual([])
  expect(look.title, `${name}'s title is set in Space Grotesk`).toMatch(/^"Space Grotesk"/)
  await page.screenshot({ path: `${SHOTS}${name}-${theme}.png`, fullPage: true })
}

for (const theme of Object.keys(THEMES) as Theme[]) {
  test(`every admin page, Jobs, sign-in and change password wear the ${theme} theme at 1280 wide`, async ({ page }) => {
    test.setTimeout(180_000)
    await page.setViewportSize(SIZE)
    await signedInAsAdmin(page)
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    const own = await adminId(page)
    for (const [name, path] of [...PAGES, ['user-work', `/admin/users/${own}`] as const]) {
      await page.goto(path)
      await looksRight(page, theme, name)
    }
    await signOut(page, ADMIN.username)
    await expect(page).toHaveURL(/\/login$/)
    await looksRight(page, theme, 'sign-in')
  })
}
