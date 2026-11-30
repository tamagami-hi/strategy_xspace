import { type Locator, type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, csrfOf, fromTheMenu, signedInAsAdmin } from './support'

const VIEWPORT = { width: 1280, height: 800 }
const WIDE = { width: 2400, height: 1500 }
const DAY = '2026-10-28'
const HUNDREDTHS = 100
const STRATEGY = 'the still straddle'
const ENDED_WITHIN_MS = 60_000
const STRIP = '[role="group"][aria-label="The day watched"]'
const TOP_PADDING = 0.5
const PLOT = '.tv-lightweight-charts table tr:first-child > td:nth-child(2) canvas'

interface PlotWatch {
  seen: number[][]
  watching: boolean
}

declare global {
  interface Window {
    __plots: PlotWatch
  }
}

function watchPlots(page: Page) {
  return page.evaluate((plot) => {
    const watch: PlotWatch = { seen: [], watching: true }
    window.__plots = watch
    const look = () => {
      if (!watch.watching) {
        return
      }
      document.querySelectorAll('section[aria-label^="Chart "]').forEach((pane, at) => {
        const width = pane.querySelector<HTMLCanvasElement>(plot)?.width
        const widths = watch.seen[at] ?? []
        if (width !== undefined && widths.at(-1) !== width) {
          watch.seen[at] = [...widths, width]
        }
      })
      requestAnimationFrame(look)
    }
    look()
  }, PLOT)
}

async function plotsKept(page: Page) {
  const seen = await page.evaluate(() => {
    window.__plots.watching = false
    return window.__plots.seen
  })
  return seen.map((widths) => (widths.length === 1 ? 'kept' : widths.join(' to ')))
}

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

function strip(page: Page) {
  return inRem(page, '[aria-label="The day watched"]')
}

function widthOf(found: Locator) {
  return found.evaluate((node, hundredths) => {
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    return Math.round((node.getBoundingClientRect().width / rem) * hundredths) / hundredths
  }, HUNDREDTHS)
}

async function heightOf(page: Page, selector: string) {
  return (await inRem(page, selector)).map(([, , , height]) => height)
}

function belowTheTopBar(page: Page) {
  return page.evaluate(
    ([found, hundredths]) => {
      const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
      const bar = document.querySelector('header')?.getBoundingClientRect().bottom ?? 0
      const strip = document.querySelector(found)?.getBoundingClientRect().top ?? 0
      return Math.round(((strip - bar) / rem) * hundredths) / hundredths
    },
    [STRIP, HUNDREDTHS] as const,
  )
}

async function savedStraddle(page: Page, name: string) {
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(name)
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${name}, version 1` })).toBeVisible()
}

async function noReplayOpen(page: Page) {
  const headers = { 'X-SSP-CSRF': await csrfOf(page) }
  const opened = await page.request.post('/api/v1/replays', { headers, data: { date: DAY, underlying: 'NIFTY' } })
  expect(opened.status()).toBe(201)
  const { replay_id: id } = (await opened.json()) as { replay_id: string }
  expect((await page.request.delete(`/api/v1/replays/${id}`, { headers })).ok()).toBe(true)
}

async function readyToWatch(page: Page) {
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText('09:15:00')
  await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(4)
  await expect(page.getByText('Reading the day…')).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'Positions and P&L' })).toBeVisible()
}

async function keptStill(page: Page, still: number[][], wide: number[][], after: string) {
  expect(await charts(page), `the charts keep their place and size after ${after}`).toEqual(still)
  expect(await strip(page), `the strip keeps its place, width and one row after ${after}`).toEqual(wide)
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
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeVisible()
  const still = await charts(page)
  const wide = await strip(page)
  await watchPlots(page)

  const speeds = page.getByRole('group', { name: 'Speed' })
  await speeds.getByRole('button', { name: '60x', exact: true }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(page.getByRole('button', { name: 'Pause', exact: true })).toBeVisible()
  await expect(clock).not.toHaveText('09:15:00')
  await keptStill(page, still, wide, 'play at 60x')

  await speeds.getByRole('button', { name: '1x', exact: true }).click()
  await expect(speeds.getByRole('button', { name: '1x', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await keptStill(page, still, wide, 'a change to 1x')

  await page.getByRole('button', { name: 'Pause' }).click()
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeVisible()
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
  expect(await plotsKept(page), "each chart's plot keeps its width in every frame from the first play to the refused press").toEqual(
    still.map(() => 'kept'),
  )
})

for (const viewport of [VIEWPORT, WIDE]) {
  test(`at ${viewport.width} wide the charts keep their place and size through a notice, the day's end and a seek back`, async ({ page }) => {
    test.setTimeout(180_000)
    await page.setViewportSize(viewport)
    await signedInAsAdmin(page)
    await closeTheSessionToday(page)
    const strategy = `${STRATEGY} at ${viewport.width}`
    await savedStraddle(page, strategy)
    await noReplayOpen(page)
    await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
    await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${strategy} (NIFTY)` })
    await page.getByRole('button', { name: 'Watch the day' }).click()
    await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText('09:15:00')
    await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: 'Four charts' }).click()
    await readyToWatch(page)
    await expect(page.getByText(/was closed first\.$/)).toHaveCount(0)
    const still = await charts(page)
    const strip = await heightOf(page, STRIP)
    expect.soft(await belowTheTopBar(page), "nothing of the shell's stands between the top bar and the strip").toBeLessThanOrEqual(TOP_PADDING)
    const day = page.getByRole('group', { name: 'The day watched' })
    const wide = await widthOf(day.getByRole('button', { name: 'Change the day' }))

    const panelWide = await widthOf(day.getByRole('button', { name: 'Hide panel' }))
    await day.getByRole('button', { name: 'Hide panel' }).click()
    expect.soft(await widthOf(day.getByRole('button', { name: 'Show panel' })), 'the panel button keeps its width').toBe(panelWide)
    expect.soft(await heightOf(page, STRIP), 'the strip keeps its height as the panel hides').toEqual(strip)
    await day.getByRole('button', { name: 'Show panel' }).click()
    await expect(page.getByRole('region', { name: 'Positions and P&L' })).toBeVisible()
    await expect.poll(() => charts(page), { message: 'the charts take their boxes again as the panel comes back' }).toEqual(still)

    await day.getByRole('button', { name: 'Change the day' }).click()
    await expect(page.getByRole('form', { name: 'Open a day' })).toBeVisible()
    const keep = day.getByRole('button', { name: 'Keep this day' })
    expect.soft(await widthOf(keep), 'the button keeps its width as the picker opens').toBe(wide)
    expect.soft(await heightOf(page, STRIP), 'the strip keeps its height as the picker opens').toEqual(strip)
    await page.getByRole('button', { name: 'Watch the day' }).click()
    await expect(page.getByText(`The earlier replay of ${DAY}, NIFTY, was closed first.`)).toBeVisible()
    await readyToWatch(page)
    expect.soft(await charts(page), 'the charts keep their place and size with a notice shown').toEqual(still)

    const slider = page.getByRole('slider', { name: 'Seek' })
    await slider.focus()
    await page.keyboard.press('End')
    await expect(page.getByRole('status', { name: 'End of the day' })).toBeVisible({ timeout: ENDED_WITHIN_MS })
    expect.soft(await charts(page), 'the charts keep their place and size once the day has ended').toEqual(still)
    expect.soft(await heightOf(page, STRIP), 'the strip keeps its height once the day has ended').toEqual(strip)
    await page.getByRole('button', { name: 'Hide the end of the day' }).click()
    await expect(page.getByRole('status', { name: 'End of the day' })).toHaveCount(0)
    await expect.soft(page.getByRole('button', { name: 'Play' }), 'Play takes the focus from the hidden end').toBeFocused()
    expect.soft(await charts(page), 'the charts keep their place and size once the end of the day is hidden').toEqual(still)

    await slider.focus()
    await page.keyboard.press('Home')
    await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText('09:15:00')
    await expect(page.getByRole('status', { name: 'End of the day' })).toHaveCount(0)
    expect.soft(await charts(page), 'the charts keep their place and size once sought back before the end').toEqual(still)
  })
}
