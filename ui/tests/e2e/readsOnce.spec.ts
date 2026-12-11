import { type Page, type Request, expect, test } from '@playwright/test'
import { jobsBeyond } from './jobsBeyond'
import { ACTIVE_JOBS, buildAndRun, closeTheSessionToday, roomForJobs, signedInAsAdmin, RUN_JOBS, patiently } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const PAGE_OF_JOBS = 100
const BURST = 40
const WELL_UNDER = (BURST * 4) / 5
let runPath = ''

function counted(page: Page) {
  const started = Date.now()
  const seen: string[] = []
  const listener = (request: Request) => {
    const url = new URL(request.url())
    if (url.pathname.startsWith('/api/')) {
      seen.push(`${Date.now() - started} ms ${request.method()} ${url.pathname}${url.search}`)
    }
  }
  page.on('request', listener)
  return () => {
    page.off('request', listener)
    return seen
  }
}

function readTwice(seen: string[]) {
  const reads = seen.map((line) => line.split(' ').slice(2).join(' ')).filter((read) => read.startsWith('GET '))
  return [...new Set(reads.filter((read, at) => reads.indexOf(read) !== at))]
}

function aroundTheLogin(seen: string[]) {
  const login = seen.findIndex((line) => line.endsWith('POST /api/v1/auth/login'))
  return [seen.slice(0, login), seen.slice(login + 1)]
}

async function activeJobs(page: Page) {
  const jobs = (await (await patiently(() => page.request.get(ACTIVE_JOBS))).json()) as { total: number }
  return jobs.total
}

test('a run to replay, the newest, so the overview draws it among its latest, beside more jobs than a page holds', async ({
  page,
}) => {
  test.setTimeout(240_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await roomForJobs(page, RUN_JOBS)
  await buildAndRun(page, 'the replayed straddle')
  runPath = new URL(page.url()).pathname
  await expect.poll(() => activeJobs(page), { timeout: 90_000 }).toBe(0)
  await jobsBeyond(page, PAGE_OF_JOBS)
})

test('from sign-in to Play, the run page and the replay read each thing once, well under the burst', async ({ page }) => {
  test.setTimeout(90_000)
  const stop = counted(page)
  await signedInAsAdmin(page)
  await page.getByRole('navigation', { name: 'Pages' }).getByRole('link', { name: 'Runs', exact: true }).click()
  await page.locator(`a[href="${runPath}"]`).first().click()
  await expect(page).toHaveURL(new RegExp(`${runPath}$`))
  await page.getByRole('tab', { name: 'Days' }).click()
  await page.getByRole('cell', { name: DAY }).first().click()
  await expect(page).toHaveURL(/\/replay\?/)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible()
  const seen = stop()
  console.log(`reads from sign-in to Play: ${seen.length} API requests\n${seen.join('\n')}`)
  for (const part of aroundTheLogin(seen)) {
    expect(readTwice(part), 'each thing read once').toEqual([])
  }
  expect(seen.length, `well under the burst of ${BURST}`).toBeLessThanOrEqual(WELL_UNDER)
})
