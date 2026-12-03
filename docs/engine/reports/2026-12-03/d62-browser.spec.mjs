import { test, expect } from '@playwright/test'
import { readFileSync, writeFileSync } from 'node:fs'

const ADMIN = { username: 'e2e-admin', password: 'the end-to-end admin password' }
const DAY = process.env.SPEED_DAY ?? '2026-11-27'
const PLAY_MS = Number(process.env.SPEED_PLAY_MS ?? 30_000)
const LINES = process.env.SPEED_LINES === 'on'
const OUT = process.env.SPEED_OUT
const WHICH = process.env.SPEED_STRATEGY
const SPEC = JSON.parse(readFileSync(new URL(`../${WHICH}.json`, import.meta.url)))
const NAME = `D62 ${WHICH}`
const LATE_S = 5 * 3600 + 15 * 60

async function csrf(page) {
  return (await (await page.request.get('/api/v1/auth/me')).json()).csrf_token
}

async function control(page, id, body) {
  const started = Date.now()
  const answer = await page.request.post(`/api/v1/replays/${id}/control`, { headers: { 'X-SSP-CSRF': await csrf(page) }, data: body })
  expect(answer.status(), await answer.text()).toBe(200)
  return Date.now() - started
}

function watchFrames() {
  window.__frames = []
  window.__long = []
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) window.__long.push({ at: entry.startTime, ms: entry.duration })
  }).observe({ type: 'longtask', buffered: true })
  const tick = (now) => {
    window.__frames.push(now)
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
  window.__framesBetween = (from, to) => {
    const frames = window.__frames.filter((t) => t >= from && t <= to)
    const gaps = frames.slice(1).map((t, i) => t - frames[i]).sort((a, b) => a - b)
    const q = (p) => (gaps.length ? gaps[Math.min(gaps.length - 1, Math.floor(p * gaps.length))] : null)
    const long = window.__long.filter((l) => l.at >= from && l.at <= to)
    return {
      frames: frames.length,
      fps: frames.length / ((to - from) / 1000),
      gap_p50_ms: q(0.5),
      gap_p95_ms: q(0.95),
      gap_p99_ms: q(0.99),
      gap_max_ms: gaps.length ? gaps[gaps.length - 1] : null,
      gaps_over_50ms: gaps.filter((g) => g > 50).length,
      long_tasks: long.length,
      long_total_ms: long.reduce((s, l) => s + l.ms, 0),
      long_max_ms: long.reduce((m, l) => Math.max(m, l.ms), 0),
    }
  }
}

test('replay at 60x', async ({ page }) => {
  await page.goto('/')
  await page.getByLabel('Username').fill(ADMIN.username)
  await page.getByLabel('Password').fill(ADMIN.password)
  await page.getByRole('button', { name: 'Sign in' }).click()
  await expect(page.getByRole('button', { name: `Account: ${ADMIN.username}` })).toBeVisible()
  const listed = await (await page.request.get('/api/v1/strategies?limit=100')).json()
  if (!listed.items.some((row) => row.name === NAME)) {
    const made = await page.request.post('/api/v1/strategies', { headers: { 'X-SSP-CSRF': await csrf(page) }, data: { name: NAME, description: 'D62', spec: { ...SPEC, name: NAME } } })
    expect(made.status(), await made.text()).toBe(201)
  }
  await page.addInitScript(watchFrames)
  if (process.env.SPEED_THROTTLE) {
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: Number(process.env.SPEED_THROTTLE) })
  }
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${NAME} (NIFTY)` })
  const opened = page.waitForResponse((answer) => answer.url().endsWith('/api/v1/replays') && answer.request().method() === 'POST')
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const body = await (await opened).json()
  const id = body.replay_id
  const grid = body.grid
  await expect(page.getByRole('form', { name: 'Open a day' })).toBeHidden()
  await page.waitForTimeout(3000)
  const out = { strategy: WHICH, day: DAY, lines_on: LINES, throttle: process.env.SPEED_THROTTLE ?? null }
  if (LINES) {
    out.lines_checked = []
    for (let n = 1; n <= 6; n += 1) {
      const chart = page.getByRole('region', { name: `Chart ${n}`, exact: true })
      if ((await chart.count()) === 0) continue
      await chart.getByRole('button', { name: /^Indicators/ }).click()
      const boxes = chart.getByRole('group', { name: 'Strategy lines' }).getByRole('checkbox')
      const count = await boxes.count()
      for (let at = 0; at < count; at += 1) await boxes.nth(at).check()
      out.lines_checked.push(count)
      await page.keyboard.press('Escape')
      await page.waitForTimeout(500)
    }
  }
  await control(page, id, { action: 'speed', speed: 60 })
  const start = await page.evaluate(() => performance.now())
  await control(page, id, { action: 'play' })
  await page.waitForTimeout(PLAY_MS)
  await control(page, id, { action: 'pause' })
  const end = await page.evaluate(() => performance.now())
  out.play = await page.evaluate(([a, b]) => window.__framesBetween(a, b), [start, end])
  const state = await (await page.request.get(`/api/v1/replays/${id}`)).json()
  out.play.replayed_s = (state.ts - grid.first_ts) / 1000
  await page.waitForTimeout(1500)
  await control(page, id, { action: 'seek', ts: grid.first_ts + LATE_S * 1000 })
  await page.waitForTimeout(3000)
  const lateStart = await page.evaluate(() => performance.now())
  await control(page, id, { action: 'play' })
  await page.waitForTimeout(PLAY_MS)
  await control(page, id, { action: 'pause' })
  const lateEnd = await page.evaluate(() => performance.now())
  out.play_late = await page.evaluate(([a, b]) => window.__framesBetween(a, b), [lateStart, lateEnd])
  await page.waitForTimeout(1500)
  const seekStart = await page.evaluate(() => performance.now())
  out.seek_end_server_ms = await control(page, id, { action: 'seek', ts: grid.last_ts })
  const clock = new Date(grid.last_ts).toLocaleTimeString('en-GB', { timeZone: 'Asia/Kolkata', hour12: false })
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText(clock, { timeout: 60_000 })
  await page.waitForTimeout(3000)
  const seekEnd = await page.evaluate(() => performance.now())
  out.seek_end = await page.evaluate(([a, b]) => window.__framesBetween(a, b), [seekStart, seekEnd])
  writeFileSync(OUT, JSON.stringify(out, null, 1))
  await page.request.delete(`/api/v1/replays/${id}`, { headers: { 'X-SSP-CSRF': await csrf(page) } })
})
