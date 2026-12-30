import { mkdirSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Page, expect, test } from '@playwright/test'
import { FIXTURE_ORIGIN, signedIn } from './fixtureApp'
import { fromTheMenu } from './support'
import { faultsOf } from './whatifLook'
import { type WhatIfWorld, WORLD_HOOK_MS, startWhatIfWorld, stopWhatIfWorld } from './whatifWorld'

const KEPT = fileURLToPath(new URL('../../../.temp/e2e/whatif/real/', import.meta.url))
const DRAWN_WITHIN_MS = 30_000
const READ_WITHIN_MS = 15_000
const TABS = [
  ['Charts', 'Charts', /NIFTY ATM IV/],
  ['Lines', 'Lines', /Normal/],
  ['Chain', 'Chain', /the index stands at [\d,.]+/],
  ['Why', 'Why', /Why the price moved[\s\S]*₹[\d,.]+/],
  ['Time', 'Time', /What goes, and by when|time value|not tested/i],
  ['Turns', 'Days that turn', /past days/],
  ['Basis', 'What it rests on', /past days had as much time left/],
  ['Table', 'Table', /NIFTY[\s\S]*End[\s\S]*the market counts with a volatility of [\d.]+%/],
  ['Dictionary', 'What the words mean', /Closest paths/],
] as const

let world: WhatIfWorld | undefined

test.use({ baseURL: FIXTURE_ORIGIN, viewport: { width: 1280, height: 720 }, actionTimeout: 10_000 })

test.beforeAll(async () => {
  test.setTimeout(WORLD_HOOK_MS)
  world = await startWhatIfWorld()
})

test.afterAll(async () => {
  await stopWhatIfWorld(world)
})

function keepsTheAnswers(page: Page) {
  const answers: { asked: string; status: number; body: unknown }[] = []
  page.on('response', async (reply) => {
    const { pathname, search } = new URL(reply.url())
    if (!/\/what-if|\/replays|\/live\//.test(pathname) || pathname.endsWith('/events')) {
      return
    }
    const body: unknown = await reply.json().catch(() => null)
    answers.push({ asked: `${reply.request().method()} ${pathname}${search}`, status: reply.status(), body })
  })
  return answers
}

async function stands(page: Page, clock: string) {
  await expect(page.getByRole('group', { name: 'Where it stands' }).getByText(`The picture stands on ${clock}`)).toBeVisible({ timeout: DRAWN_WITHIN_MS })
}

test('a what-if runs through the real server: its nine tabs, an added line, a kept picture and a step on', async ({ page }) => {
  test.setTimeout(180_000)
  mkdirSync(KEPT, { recursive: true })
  const answers = keepsTheAnswers(page)
  const shot = async (name: string) => {
    await expect(page.getByText('Reading the day…')).toHaveCount(0)
    await page.screenshot({ path: `${KEPT}${name}.png` })
    expect.soft(await faultsOf(page), name).toEqual([])
  }
  const softly = async (name: string, work: () => Promise<void>) => {
    const failed = await work().then(
      () => null,
      (error: Error) => error.message,
    )
    expect.soft(failed, name).toBeNull()
  }
  try {
    await signedIn(page)
    await fromTheMenu(page, 'What if')
    await page.getByRole('combobox', { name: 'Day' }).selectOption(world?.day ?? '')
    await page.getByLabel('Minute', { exact: true }).fill('14:30')
    await page.getByRole('button', { name: 'Start' }).click()
    await stands(page, '14:30')
    const charts = page.getByRole('region', { name: /^Chart \d of \d: / })
    await expect(charts).toHaveCount(3)
    await expect(charts.getByText('Tried on open days, not yet on unseen ones')).toHaveCount(0)
    await expect(page.getByText('Tried on open days, not yet on unseen ones', { exact: true })).toHaveCount(1)
    await shot('start')

    await page.getByRole('button', { name: 'On one minute' }).click()
    await stands(page, '14:31')
    for (const [name, title, holds] of TABS) {
      await softly(name, async () => {
        await page.getByRole('tab', { name, exact: true }).click()
        const panel = page.getByRole('tabpanel', { name: title })
        await expect(panel).toContainText(holds, { timeout: READ_WITHIN_MS })
        await expect(panel.getByText(/^Reading/)).toHaveCount(0)
        await expect.soft(panel.getByRole('alert'), name).toHaveCount(0)
        await expect.soft(panel, name).not.toHaveText(/\b[a-z]+_[a-z_]+\b|undefined|NaN/)
        writeFileSync(`${KEPT}${name}.txt`, await panel.innerText())
      })
      await shot(name.toLowerCase())
    }

    await softly('an added line', async () => {
      await page.getByRole('tab', { name: 'Lines', exact: true }).click()
      const lines = page.getByRole('tabpanel', { name: 'Lines' })
      await lines.getByRole('combobox', { name: 'One more line' }).selectOption({ label: 'A target' })
      await lines.getByRole('spinbutton', { name: 'Reaches' }).fill('25100')
      await lines.getByRole('textbox', { name: 'By' }).fill('15:00')
      await lines.getByRole('button', { name: /^Add/ }).click()
      await expect(lines.getByRole('button', { name: 'Replace the added line' })).toBeVisible({ timeout: READ_WITHIN_MS })
      await expect(lines.getByRole('table', { name: 'The figures of the lines' })).toContainText('Added', { timeout: READ_WITHIN_MS })
    })
    await shot('added')
    for (const [name] of TABS.slice(2, 5)) {
      await softly(`${name} on the added line`, async () => {
        await page.getByRole('tab', { name, exact: true }).click()
        await page.waitForTimeout(3_000)
        await expect(page.getByRole('tabpanel').getByRole('alert')).toHaveCount(0)
      })
      await shot(`${name.toLowerCase()}-added`)
    }

    await page.getByRole('button', { name: 'On one minute' }).click()
    await stands(page, '14:32')
    await expect.soft(page.getByText('Paths ranked since 14:31')).toBeVisible()
    await softly('a kept picture', async () => {
      await page.getByRole('button', { name: 'Keep this picture' }).click()
      await expect(page.getByText('Paths ranked since 14:32')).toBeVisible()
    })
    await page.getByRole('button', { name: 'On one minute' }).click()
    await stands(page, '14:33')
    await expect.soft(page.getByText('Paths ranked since 14:32')).toBeVisible()
    await shot('on')
    await softly('a reload', async () => {
      await page.reload()
      await stands(page, '14:30')
      await page.getByRole('button', { name: 'Hide the note' }).click()
    })
    await shot('reloaded')
  } finally {
    writeFileSync(`${KEPT}answers.json`, JSON.stringify(answers))
  }
})
