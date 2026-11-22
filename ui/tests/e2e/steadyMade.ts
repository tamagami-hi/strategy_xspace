import { type Page, expect } from '@playwright/test'
import { signedInAsAdmin } from './support'
import { DESKTOP, forget, slowAnswers, watchFrames } from './steadiness'

export const NAME = 'the steady straddle'

export interface Made {
  run: string
  strategy: string
  version: string
  sweep: string
  analysis: string
}

export function idOf(path: string) {
  return path.split('/').at(-1) ?? ''
}

async function read<T>(page: Page, path: string): Promise<T> {
  const answered = await page.request.get(path)
  expect(answered.ok(), path).toBe(true)
  return (await answered.json()) as T
}

export async function theMade(page: Page): Promise<Made> {
  const strategies = await read<{ items: { id: string; name: string }[] }>(page, '/api/v1/strategies?limit=500')
  const strategy = strategies.items.find((each) => each.name === NAME)?.id ?? ''
  const runs = await read<{ items: { id: string; strategy: { id: string } }[] }>(page, '/api/v1/runs?limit=500')
  const run = runs.items.find((each) => each.strategy.id === strategy)?.id ?? ''
  const sweeps = await read<{ items: { id: string }[] }>(page, `/api/v1/sweeps?strategy_id=${strategy}&limit=1`)
  const detail = await read<{ analyses: { analysis_id: string }[] }>(page, `/api/v1/runs/${run}`)
  expect(strategy, 'the steady straddle').not.toBe('')
  return {
    run: `/runs/${run}`,
    strategy,
    version: '1',
    sweep: `/sweeps/${sweeps.items[0]?.id ?? ''}`,
    analysis: `/analyses/${detail.analyses[0]?.analysis_id ?? ''}`,
  }
}

export function running(body: Record<string, unknown>) {
  return { ...body, status: 'running', finished_ts: null }
}

export function aJobRunning(body: Record<string, unknown>) {
  const items = body.items as Record<string, unknown>[]
  return { ...body, items: items.map((job, at) => (at === 0 ? { ...running(job), started_ts: job.created_ts } : job)) }
}

const API = /\/api\/v1\/(?!jobs\/stream)/

export async function signedInWatched(page: Page, viewport = DESKTOP, slow = false) {
  await page.setViewportSize(viewport)
  await watchFrames(page)
  await signedInAsAdmin(page)
  if (slow) {
    await slowAnswers(page, API)
  }
}

export async function menuLinks(page: Page, phone: boolean) {
  const nav = phone
    ? page.getByRole('dialog', { name: 'Menu' }).getByRole('navigation', { name: 'Pages' })
    : page.getByRole('navigation', { name: 'Pages' })
  if (phone) {
    await page.getByRole('button', { name: 'Open the menu' }).click()
  }
  const links = await nav.getByRole('link').evaluateAll((found) =>
    found.map((link) => ({ name: (link.textContent ?? '').trim(), href: link.getAttribute('href') ?? '' })),
  )
  if (phone) {
    await page.keyboard.press('Escape')
  }
  return links
}

export async function throughTheMenu(page: Page, name: string, phone: boolean) {
  if (phone) {
    await page.getByRole('button', { name: 'Open the menu' }).click()
    await expect(page.getByRole('dialog', { name: 'Menu' })).toBeVisible()
  }
  await forget(page)
  await page.getByRole('navigation', { name: 'Pages' }).getByRole('link', { name, exact: true }).click()
}
