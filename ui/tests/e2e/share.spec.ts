import { fileURLToPath } from 'node:url'
import { type Browser, type Page, expect, test } from '@playwright/test'
import { ADMIN, buildAndRun, closeTheSessionToday, csrfOf, fromTheMenu, signIn, signedInAsAdmin, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const SIZE = { width: 1280, height: 800 } as const
const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/sharepage/shots/', import.meta.url))
const THEMES = { dark: 'rgb(11, 14, 17)', light: 'rgb(244, 246, 248)' } as const
const SHARER = { username: 'e2e-sharer', password: '', chosen: 'the sharer keeps this phrase' }
const TAKER = { username: 'e2e-taker', password: '', chosen: 'the taker keeps this phrase' }
const STRATEGY = 'the shared straddle'
const made = { run: '', runName: '', copy: '' }

type Who = typeof SHARER

async function madeUser(admin: Page, browser: Browser, who: Who) {
  const created = await patiently(async () => admin.request.post('/api/v1/admin/users', {
    headers: { 'X-SSP-CSRF': await csrfOf(admin) },
    data: { username: who.username },
  }))
  expect(created.status()).toBe(201)
  who.password = ((await created.json()) as { one_time_password: string }).one_time_password
  const page = await (await browser.newContext()).newPage()
  await signIn(page, who)
  await page.getByLabel('Current password').fill(who.password)
  await page.getByLabel('New password', { exact: true }).fill(who.chosen)
  await page.getByLabel('New password again').fill(who.chosen)
  await page.getByRole('button', { name: /change/i }).click()
  await expect(page).not.toHaveURL(/\/change-password$/)
  await page.context().close()
}

async function as(browser: Browser, who: Who) {
  const page = await (await browser.newContext({ viewport: SIZE })).newPage()
  await signIn(page, { username: who.username, password: who.chosen })
  await expect(page.getByRole('button', { name: `Account: ${who.username}` })).toBeVisible()
  return page
}

function bell(page: Page) {
  return page.getByRole('banner').getByRole('button', { name: /^Notifications/ })
}

async function openBell(page: Page) {
  await bell(page).click()
  return page.getByRole('menu', { name: 'Notifications' })
}

async function pick(page: Page, usernames: string[]) {
  const picker = page.getByRole('group', { name: 'Share with' })
  for (const username of usernames) {
    await picker.getByRole('checkbox', { name: username, exact: true }).check()
  }
}

test('the admin makes two users, who each choose a password', async ({ page, browser }) => {
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await madeUser(page, browser, SHARER)
  await madeUser(page, browser, TAKER)
})

test('a user shares a run read-only with two users picked from the list, typing nothing', async ({ browser }) => {
  test.setTimeout(120_000)
  const page = await as(browser, SHARER)
  await buildAndRun(page, STRATEGY)
  await fromTheMenu(page, 'Share')
  await expect(page.getByRole('heading', { level: 1, name: 'Share' })).toBeVisible()
  const runs = page.getByRole('combobox', { name: 'Run', exact: true })
  const own = runs.getByRole('option').nth(1)
  made.run = (await own.getAttribute('value')) ?? ''
  made.runName = ((await own.textContent()) ?? '').trim()
  expect(made.runName).toContain(STRATEGY)
  await runs.selectOption(made.run)
  await expect(page.getByRole('button', { name: 'Share read-only' })).toBeDisabled()
  await pick(page, [TAKER.username, ADMIN.username])
  await expect(page.getByText(`2 chosen: ${TAKER.username}, ${ADMIN.username}`)).toBeVisible()
  await page.getByRole('button', { name: 'Share read-only' }).click()
  const told = page.getByRole('list', { name: 'What was sent' })
  await expect(told.getByRole('listitem')).toHaveText([
    `Shared ${made.runName} with ${TAKER.username}`,
    `Shared ${made.runName} with ${ADMIN.username}`,
  ])
  const given = page.getByRole('table', { name: 'What you shared and gave' })
  await expect(given.getByRole('row')).toHaveCount(3)
  await expect(given).toContainText('Run, read-only')
  await page.context().close()
})

test('a copy tells its receiver, who opens it from the bell and finds it read, the bar unmoved', async ({ browser }) => {
  test.setTimeout(60_000)
  const sharer = await as(browser, SHARER)
  await fromTheMenu(sharer, 'Share')
  await sharer.getByRole('radio', { name: 'A strategy' }).check()
  await sharer.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: STRATEGY })
  await pick(sharer, [TAKER.username])
  await sharer.getByRole('button', { name: 'Give a copy' }).click()
  await expect(sharer.getByRole('list', { name: 'What was sent' })).toHaveText(
    `${TAKER.username} has a copy of ${STRATEGY}, version 1`,
  )
  await sharer.context().close()

  const taker = await as(browser, TAKER)
  await expect(bell(taker)).toHaveAccessibleName('Notifications: 2 unread')
  const theme = taker.getByRole('banner').getByLabel('Theme')
  const before = await theme.boundingBox()
  const list = await openBell(taker)
  await expect(list.getByRole('menuitem', { name: `${SHARER.username} shared the run ${made.runName} with you` })).toBeVisible()
  await list.getByRole('menuitem', { name: `${SHARER.username} gave you a copy of ${STRATEGY}` }).click()
  await expect(taker).toHaveURL(/\/strategies\/[0-9a-f-]+$/)
  made.copy = new URL(taker.url()).pathname
  await expect(taker.getByRole('heading', { level: 1, name: STRATEGY })).toBeVisible()
  await expect(bell(taker)).toHaveAccessibleName('Notifications: 1 unread')
  const again = await openBell(taker)
  await expect(again.getByRole('menuitem', { name: `${SHARER.username} gave you a copy of ${STRATEGY}` })).not.toHaveAccessibleDescription(
    /unread/,
  )
  await again.getByRole('menuitem', { name: 'Mark all read' }).click()
  await expect(bell(taker)).toHaveAccessibleName('Notifications')
  expect(await theme.boundingBox()).toEqual(before)
  await taker.context().close()
})

test('the admin filters every share by user and stops one, naming both users, who are told', async ({ page, browser }) => {
  await page.setViewportSize(SIZE)
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'Share')
  const every = page.getByRole('table', { name: 'Every share and copy' })
  await expect(every.getByRole('row').filter({ hasText: TAKER.username })).toHaveCount(2)
  await expect(every.getByRole('row').filter({ hasText: ADMIN.username }).first()).toBeVisible()
  const users = (await (await patiently(() => page.request.get('/api/v1/admin/users'))).json()) as { items: { id: string; username: string }[] }
  const taker = users.items.find((user) => user.username === TAKER.username)?.id ?? ''
  await page.getByLabel('Shared by or with').selectOption(taker)
  await expect(every.getByRole('row')).toHaveCount(3)
  await every.getByRole('button', { name: `Stop sharing ${made.runName} with ${TAKER.username}` }).click()
  const dialog = page.getByRole('alertdialog', { name: 'Confirm the change' })
  await expect(dialog).toContainText(`Stop sharing ${SHARER.username}'s run ${made.runName} with ${TAKER.username}: both are told.`)
  await dialog.getByRole('button', { name: 'Confirm' }).click()
  await expect(every.getByRole('row')).toHaveCount(2)
  await expect(every).toContainText('Copy of')

  const sharer = await as(browser, SHARER)
  const sharerList = await openBell(sharer)
  await expect(
    sharerList.getByRole('menuitem', { name: `${ADMIN.username} stopped sharing your run ${made.runName} with ${TAKER.username}` }),
  ).toBeVisible()
  await sharer.context().close()
  const takerPage = await as(browser, TAKER)
  const takerList = await openBell(takerPage)
  await expect(
    takerList.getByRole('menuitem', {
      name: `${ADMIN.username} stopped sharing ${SHARER.username}'s run ${made.runName} with you`,
    }),
  ).toBeVisible()
  await takerPage.goto(`/runs/${made.run}`)
  await expect(takerPage.getByRole('group', { name: 'Net profit' })).toHaveCount(0)
  await takerPage.context().close()
})

for (const theme of Object.keys(THEMES) as (keyof typeof THEMES)[]) {
  test(`the Share page and the bell wear the ${theme} theme at 1280 wide`, async ({ page }) => {
    await page.setViewportSize(SIZE)
    await signedInAsAdmin(page)
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    await fromTheMenu(page, 'Share')
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
    await expect(page.getByRole('table', { name: 'Every share and copy' }).getByRole('row').nth(1)).toBeVisible()
    await expect(page.getByRole('alert')).toHaveCount(0)
    const look = await page.evaluate(() => ({
      body: getComputedStyle(document.body).backgroundColor,
      wide: document.documentElement.scrollWidth,
      title: getComputedStyle(document.querySelector('h1') as Element).fontFamily,
      figure: getComputedStyle(document.querySelector('main td') as Element).fontFamily,
      picker: Number.parseFloat(getComputedStyle(document.querySelector('main fieldset:has(input[type="search"])') as Element).borderTopLeftRadius),
    }))
    expect(look.body).toBe(THEMES[theme])
    expect(look.wide).toBeLessThanOrEqual(SIZE.width)
    expect(look.title).toMatch(/^"Space Grotesk"/)
    expect(look.figure).toMatch(/^"IBM Plex Mono"/)
    expect(look.picker).toBeGreaterThan(0)
    await page.screenshot({ path: `${SHOTS}share-${theme}.png`, fullPage: true })
    const list = await openBell(page)
    await expect(list).toBeVisible()
    expect(await list.evaluate((element) => getComputedStyle(element).backgroundColor)).not.toBe('rgba(0, 0, 0, 0)')
    await expect(list).toHaveCSS('opacity', '1')
    await page.screenshot({ path: `${SHOTS}bell-${theme}.png` })
  })
}
