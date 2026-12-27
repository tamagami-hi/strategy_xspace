import { type Browser, type Page, expect, test } from '@playwright/test'
import { ADMIN, signIn, signedInAsAdmin, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const CRAWLER = { username: 'e2e-crawler', password: '', chosen: 'a crawler picks this phrase' }
const SIZES = [
  { name: '1280 wide', width: 1280, height: 800 },
  { name: '375 wide', width: 375, height: 812 },
] as const
const PAUSE_BETWEEN_PAGES_MS = 400
const MAX_PAGES = 120

const SHELL_ROUTES: readonly (readonly [string, RegExp])[] = [
  ['/', /^\/$/],
  ['/runs', /^\/runs$/],
  ['/runs/new', /^\/runs\/new$/],
  ['/runs/$id', /^\/runs\/[^/]+$/],
  ['/sweeps', /^\/sweeps$/],
  ['/sweeps/new', /^\/sweeps\/new$/],
  ['/sweeps/$id', /^\/sweeps\/[^/]+$/],
  ['/analyses/$id', /^\/analyses\/[^/]+$/],
  ['/strategies', /^\/strategies$/],
  ['/strategies/new', /^\/strategies\/new$/],
  ['/strategies/$id', /^\/strategies\/[^/]+$/],
  ['/strategies/$id/v/$version', /^\/strategies\/[^/]+\/v\/[^/]+$/],
  ['/compare', /^\/compare$/],
  ['/replay', /^\/replay$/],
  ['/simulator', /^\/simulator$/],
  ['/what-if', /^\/what-if$/],
  ['/jobs', /^\/jobs$/],
  ['/shared', /^\/shared$/],
  ['/share', /^\/share$/],
  ['/analyses', /^\/analyses$/],
  ['/change-password', /^\/change-password$/],
  ['/docs', /^\/docs$/],
]
const ADMIN_ROUTES: readonly (readonly [string, RegExp])[] = [
  ['/admin/users/$id', /^\/admin\/users\/[^/]+$/],
  ['/admin/*', /^\/admin(\/[a-z-]+)+$/],
]
const ADMIN_PROBES = ['/admin/users', '/admin/market', '/admin/costs', '/admin/jobs', '/admin/health']

type Role = 'admin' | 'plain'

function routeOf(path: string, role: Role) {
  const table = role === 'admin' ? [...SHELL_ROUTES, ...ADMIN_ROUTES] : SHELL_ROUTES
  return table.find(([, pattern]) => pattern.test(path))?.[0]
}

function normal(href: string, origin: string) {
  const url = new URL(href, origin)
  if (url.origin !== origin || url.pathname.startsWith('/api') || url.pathname.startsWith('/health')) {
    return undefined
  }
  return url.pathname.length > 1 ? url.pathname.replace(/\/$/, '') : url.pathname
}

async function localLinks(page: Page) {
  const hrefs = await page.locator('a[href]').evaluateAll((all) => all.map((each) => each.getAttribute('href') ?? ''))
  const origin = new URL(page.url()).origin
  return [...new Set(hrefs.map((href) => normal(href, origin)).filter((path): path is string => path !== undefined))]
}

async function menuLinks(page: Page, small: boolean) {
  if (small) {
    await page.getByRole('button', { name: 'Open the menu' }).click()
    const drawer = page.getByRole('dialog', { name: 'Menu' })
    await expect(drawer).toBeInViewport()
    const found = await localLinks(page)
    await page.keyboard.press('Escape')
    return found
  }
  return localLinks(page)
}

async function assertHealthy(page: Page, where: string) {
  const main = page.locator('main')
  await expect(main, where).toBeVisible()
  await expect(async () => {
    const text = ((await main.innerText()) ?? '').trim()
    expect(text.length, `${where} has an empty main`).toBeGreaterThan(0)
  }).toPass({ timeout: 10_000 })
  const text = await main.evaluate((element) => {
    const copy = element.cloneNode(true) as HTMLElement
    copy.querySelectorAll('table').forEach((table) => table.remove())
    return copy.textContent ?? ''
  })
  expect(text, where).not.toMatch(/something went wrong|not found/i)
  await expect(page.getByRole('alert'), where).toHaveCount(0)
}

async function crawl(page: Page, role: Role, small: boolean) {
  const followed: string[] = []
  const seen = new Set<string>()
  const queue: string[] = []
  await page.goto('/')
  await assertHealthy(page, '/')
  const entries = await menuLinks(page, small)
  for (const path of entries) {
    queue.push(path)
  }
  seen.add(routeOf('/', role) ?? '/')
  followed.push('/ (start)')
  while (queue.length > 0 && followed.length < MAX_PAGES) {
    const path = queue.shift() as string
    const route = routeOf(path, role)
    expect(route, `${path} is not a known route for the ${role}`).toBeDefined()
    const key = route === '/admin/*' ? path : (route as string)
    if (seen.has(key)) {
      continue
    }
    seen.add(key)
    await page.waitForTimeout(PAUSE_BETWEEN_PAGES_MS)
    await page.goto(path)
    const landed = new URL(page.url()).pathname
    expect(routeOf(landed, role), `${path} landed on ${landed}`).toBeDefined()
    if (role === 'plain') {
      expect(landed, `${path} reached an admin page`).not.toMatch(/^\/admin/)
    }
    await assertHealthy(page, path)
    followed.push(`${path} -> ${landed}`)
    for (const next of await localLinks(page)) {
      queue.push(next)
    }
  }
  return followed
}

async function plainUserExists(browser: Browser) {
  const context = await browser.newContext()
  const page = await context.newPage()
  await signedInAsAdmin(page)
  const me = (await (await patiently(() => page.request.get('/api/v1/auth/me'))).json()) as { csrf_token: string }
  const made = await patiently(() => page.request.post('/api/v1/admin/users', {
    headers: { 'X-SSP-CSRF': me.csrf_token },
    data: { username: CRAWLER.username },
  }))
  expect(made.status()).toBe(201)
  CRAWLER.password = ((await made.json()) as { one_time_password: string }).one_time_password
  await context.close()
  const own = await (await browser.newContext()).newPage()
  await signIn(own, CRAWLER)
  await expect(own).toHaveURL(/\/change-password$/)
  const mine = (await (await patiently(() => own.request.get('/api/v1/auth/me'))).json()) as { csrf_token: string }
  const changed = await patiently(() => own.request.post('/api/v1/auth/change-password', {
    headers: { 'X-SSP-CSRF': mine.csrf_token },
    data: { current_password: CRAWLER.password, new_password: CRAWLER.chosen },
  }))
  expect(changed.ok()).toBe(true)
  await own.context().close()
}

test('the plain user the crawl signs in as exists', async ({ browser }) => {
  await plainUserExists(browser)
})

for (const role of ['admin', 'plain'] as const) {
  for (const size of SIZES) {
    test(`the ${role} reaches every link on a page that holds, at ${size.name}`, async ({ browser }, info) => {
      test.setTimeout(240_000)
      const context = await browser.newContext({ viewport: { width: size.width, height: size.height } })
      const page = await context.newPage()
      if (role === 'admin') {
        await signIn(page, ADMIN)
      } else {
        await signIn(page, { username: CRAWLER.username, password: CRAWLER.chosen })
      }
      await expect(page.getByRole('button', { name: `Account: ${role === 'admin' ? ADMIN.username : CRAWLER.username}` })).toBeVisible()
      const followed = await crawl(page, role, size.width < 768)
      expect(followed.length).toBeGreaterThan(5)
      if (role === 'plain') {
        for (const probe of ADMIN_PROBES) {
          await page.waitForTimeout(PAUSE_BETWEEN_PAGES_MS * 5)
          await page.goto(probe)
          await expect(page, probe).toHaveURL(/\/$/)
        }
      }
      await info.attach(`links followed by the ${role} at ${size.name}`, {
        body: followed.join('\n'),
        contentType: 'text/plain',
      })
      await context.close()
    })
  }
}
