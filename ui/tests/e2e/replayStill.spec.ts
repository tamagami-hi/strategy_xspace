import { type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin } from './support'

const VIEWPORT = { width: 1280, height: 800 }
const DAY = '2026-10-28'
const HUNDREDTHS = 100

function inRem(page: Page, selector: string) {
  return page.evaluate(
    ([found, hundredths]) => {
      const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
      const round = (value: number) => Math.round((value / rem) * hundredths) / hundredths
      return [...document.querySelectorAll(found)].map((each) => {
        const box = each.getBoundingClientRect()
        return [box.top, box.left, box.width, box.height].map(round)
      })
    },
    [selector, HUNDREDTHS] as const,
  )
}

function charts(page: Page) {
  return inRem(page, 'section[aria-label^="Chart "]')
}

function chip(page: Page) {
  return inRem(page, '[data-playing]')
}

async function keptStill(page: Page, still: number[][], wide: number[][], after: string) {
  expect(await charts(page), `the charts keep their place and size after ${after}`).toEqual(still)
  expect((await chip(page)).map(([, , width]) => width), `the play chip keeps its width after ${after}`).toEqual(wide.map(([, , width]) => width))
}

test('the charts keep their place and size while the day plays, pauses, changes speed and says a refused press', async ({ page }) => {
  test.setTimeout(90_000)
  await page.setViewportSize(VIEWPORT)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toHaveText('09:15:00')
  await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: 'Four charts' }).click()
  await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(4)
  await expect(page.getByText('Reading the day…')).toHaveCount(0)
  await expect(page.getByText('Paused')).toBeVisible()
  const still = await charts(page)
  const wide = await chip(page)

  const speeds = page.getByRole('group', { name: 'Speed' })
  await speeds.getByRole('button', { name: '60x', exact: true }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByText('Playing at 60x')).toBeVisible()
  await expect(clock).not.toHaveText('09:15:00')
  await keptStill(page, still, wide, 'play at 60x')

  await speeds.getByRole('button', { name: '1x', exact: true }).click()
  await expect(page.getByText('Playing at 1x')).toBeVisible()
  await keptStill(page, still, wide, 'a change to 1x')

  await page.getByRole('button', { name: 'Pause' }).click()
  await expect(page.getByText('Paused')).toBeVisible()
  await keptStill(page, still, wide, 'pause')

  await page.route('**/api/v1/replays/*/control', (route) =>
    route.fulfill({
      status: 409,
      contentType: 'application/json',
      body: JSON.stringify({ error: { code: 'conflict', message: 'the replay refused the press' } }),
    }),
  )
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('alert')).toContainText('the replay refused the press')
  await keptStill(page, still, wide, 'a refused press')
})
