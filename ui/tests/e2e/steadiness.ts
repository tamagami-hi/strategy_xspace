import { type Page, type Request, type Route, expect, test } from '@playwright/test'

export const PHONE = { width: 375, height: 812 }
export const DESKTOP = { width: 1280, height: 720 }
export const SHIFT_LIMIT = 0.1
export const LONG_TASK_LIMIT_MS = 200
export const API_LATENCY_MS = 150
const QUIET_MS = 1_000
const SETTLE_MS = 15_000
const POLL_WAIT_MS = 30_000
const AFTER_POLL_MS = 600

interface Shift {
  value: number
  input: boolean
  at: number
  sources: string[]
}

interface Moved {
  node: Node | null
  previousRect: DOMRectReadOnly
  currentRect: DOMRectReadOnly
}

interface Watch {
  vanished: boolean
  removed: string[]
  chart: number
  texts: string[]
  start: number
  lowest: number
}

interface Steady {
  shifts: Shift[]
  longTasks: { at: number; ms: number }[]
  inflight: number
  lastNet: number
  draws: number
  watch: Watch | null
  stop: (() => void) | null
}

export interface Visit {
  where: string
  shift: number
  cls: number
  longTasks: number
  longMs: number
  longest: number
  sources: string[]
}

export interface Polled {
  where: string
  polls: number
  removed: string[]
  chart: number
  draws: number
  blanked: boolean
  shift: number
  texts: string[]
}

declare global {
  interface Window {
    __steady: Steady
  }
}

function watchTheFrames() {
  const steady: Steady = { shifts: [], longTasks: [], inflight: 0, lastNet: 0, draws: 0, watch: null, stop: null }
  Object.defineProperty(window, '__steady', { value: steady })
  const describe = (node: Node | null) => {
    if (!(node instanceof Element)) {
      return node?.nodeName ?? 'gone'
    }
    const name = node.getAttribute('aria-label') ?? (node.textContent ?? '').trim().slice(0, 40)
    return `${node.tagName.toLowerCase()}.${node.getAttribute('class') ?? ''} "${name}"`
  }
  const moved = ({ previousRect: was, currentRect: now }: Moved) =>
    `x ${Math.round(was.x)}>${Math.round(now.x)} y ${Math.round(was.y)}>${Math.round(now.y)} h ${Math.round(was.height)}>${Math.round(now.height)}`
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) {
      const shift = entry as unknown as { value: number; hadRecentInput: boolean; sources?: Moved[] }
      steady.shifts.push({
        value: shift.value,
        input: shift.hadRecentInput,
        at: entry.startTime,
        sources: (shift.sources ?? []).map((source) => `${describe(source.node)} ${moved(source)}`),
      })
    }
  }).observe({ type: 'layout-shift', buffered: true })
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) {
      steady.longTasks.push({ at: entry.startTime, ms: entry.duration })
    }
  }).observe({ type: 'longtask', buffered: true })
  const original = window.fetch.bind(window)
  window.fetch = async (...args: Parameters<typeof fetch>) => {
    steady.inflight += 1
    steady.lastNet = performance.now()
    try {
      return await original(...args)
    } finally {
      steady.inflight -= 1
      steady.lastNet = performance.now()
    }
  }
  const drawing = CanvasRenderingContext2D.prototype as unknown as Record<string, (...args: unknown[]) => unknown>
  for (const name of ['clearRect', 'fillRect', 'drawImage']) {
    const draw = drawing[name]
    drawing[name] = function (this: unknown, ...args: unknown[]) {
      steady.draws += 1
      return draw.apply(this, args)
    }
  }
}

export async function watchFrames(page: Page) {
  await page.addInitScript(watchTheFrames)
}

export async function slowAnswers(page: Page, url: RegExp, ms = API_LATENCY_MS) {
  await page.route(url, async (route) => {
    await new Promise((resolve) => setTimeout(resolve, ms))
    await route.fallback()
  })
}

export async function afterTwoFrames(page: Page) {
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))))
}

export async function forget(page: Page) {
  await page.evaluate(() => {
    window.__steady.shifts = []
    window.__steady.longTasks = []
    window.__steady.draws = 0
  })
}

export async function settle(page: Page) {
  await page.waitForFunction(
    (quiet) => {
      const steady = window.__steady
      const now = performance.now()
      const lastTask = steady.longTasks.at(-1)
      const last = Math.max(steady.lastNet, steady.shifts.at(-1)?.at ?? 0, lastTask ? lastTask.at + lastTask.ms : 0)
      return steady.inflight === 0 && now - last > quiet
    },
    QUIET_MS,
    { timeout: SETTLE_MS, polling: 100 },
  )
}

export async function measured(page: Page, where: string): Promise<Visit> {
  await settle(page)
  const read = await page.evaluate(() => {
    const { shifts, longTasks } = window.__steady
    const sum = (kept: Shift[]) => kept.reduce((total, shift) => total + shift.value, 0)
    const sources = shifts.toSorted((one, other) => other.value - one.value).slice(0, 3)
    return {
      shift: sum(shifts),
      cls: sum(shifts.filter((shift) => !shift.input)),
      longTasks: longTasks.length,
      longMs: longTasks.reduce((total, task) => total + task.ms, 0),
      longest: Math.max(0, ...longTasks.map((task) => task.ms)),
      sources: sources.map((shift) => `${shift.value.toFixed(4)} ${shift.sources.join(' | ')}`),
    }
  })
  return { where, ...read }
}

export function report(visit: Visit, held: 'shift' | 'cls' = 'shift') {
  const line = `${visit.where}: shift ${visit.shift.toFixed(4)} (cls ${visit.cls.toFixed(4)}), long tasks ${visit.longTasks} of ${Math.round(visit.longMs)} ms, longest ${Math.round(visit.longest)} ms`
  test.info().annotations.push({ type: 'steady', description: line })
  console.log(`steady ${line}${visit.sources.length > 0 ? `\n    ${visit.sources.join('\n    ')}` : ''}`)
  expect.soft(visit[held], `layout shift (${held}) on ${visit.where}`).toBeLessThan(SHIFT_LIMIT)
}

export interface Held {
  failing: (on: boolean) => void
}

export async function holdActive(page: Page, url: RegExp, edit: (body: Record<string, unknown>) => unknown): Promise<Held> {
  let held: string | null = null
  let failing = false
  await page.route(url, async (route: Route) => {
    if (route.request().method() !== 'GET') {
      await route.fallback()
      return
    }
    if (failing) {
      await route.fulfill({ status: 503, contentType: 'application/json', body: JSON.stringify({ error: { code: 'unavailable', message: 'the service is unavailable' } }) })
      return
    }
    if (held === null) {
      const response = await route.fetch()
      held = JSON.stringify(edit((await response.json()) as Record<string, unknown>))
    }
    await route.fulfill({ status: 200, contentType: 'application/json', body: held })
  })
  return { failing: (on) => (failing = on) }
}

export async function answerFixed(page: Page, url: RegExp, body: unknown) {
  await page.route(url, (route) => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body) }))
}

export async function jobEventsEvery(page: Page, retryMs: number) {
  await page.route(/\/api\/v1\/jobs\/stream$/, (route) =>
    route.fulfill({
      status: 200,
      headers: { 'content-type': 'text/event-stream', 'cache-control': 'no-store' },
      body: `retry: ${retryMs}\nevent: job\ndata: {}\n\n`,
    }),
  )
}

function startWatching(kept: string | null) {
  const main = document.querySelector('main') ?? document.body
  const inChart = (node: Node) =>
    (node instanceof Element ? node : node.parentElement)?.closest('[role="img"], .js-plotly-plot, canvas') != null
  const describe = (node: Node) =>
    node instanceof Element ? `${node.tagName.toLowerCase()} "${(node.textContent ?? '').trim().slice(0, 40)}"` : 'text'
  const watch: Watch = {
    vanished: false,
    removed: [],
    chart: 0,
    texts: [],
    start: main.textContent?.length ?? 0,
    lowest: Infinity,
  }
  watch.lowest = watch.start
  const observer = new MutationObserver((mutations) => {
    for (const mutation of mutations) {
      if (inChart(mutation.target)) {
        watch.chart += 1
        continue
      }
      if (mutation.type === 'characterData') {
        watch.texts.push((mutation.target.textContent ?? '').slice(0, 40))
      }
      mutation.removedNodes.forEach((node) => {
        if (node instanceof Element || (node.textContent ?? '').trim() !== '') {
          watch.removed.push(describe(node))
        }
      })
    }
    watch.lowest = Math.min(watch.lowest, main.textContent?.length ?? 0)
    watch.vanished ||= kept !== null && window.__steady.inflight > 0 && document.querySelector(kept) === null
  })
  observer.observe(document.getElementById('root') ?? document.body, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
  })
  window.__steady.watch = watch
  window.__steady.stop = () => observer.disconnect()
  window.__steady.draws = 0
  window.__steady.shifts = []
}

export async function throughPolls(page: Page, where: string, polled: RegExp, polls = 2): Promise<Polled> {
  await settle(page)
  let seen = 0
  const count = (request: Request) => {
    if (polled.test(request.url())) {
      seen += 1
    }
  }
  await page.evaluate(startWatching, null)
  page.on('requestfinished', count)
  await expect.poll(() => seen, { timeout: POLL_WAIT_MS, message: `${where}: polls of ${polled}` }).toBeGreaterThanOrEqual(polls)
  await page.waitForTimeout(AFTER_POLL_MS)
  page.off('requestfinished', count)
  const read = await page.evaluate(() => {
    const steady = window.__steady
    steady.stop?.()
    const watch = steady.watch as Watch
    return {
      removed: watch.removed,
      chart: watch.chart,
      draws: steady.draws,
      blanked: watch.lowest < watch.start,
      shift: steady.shifts.reduce((total, shift) => total + shift.value, 0),
      texts: watch.texts,
    }
  })
  return { where, polls: seen, ...read }
}

export function reportPolls(polled: Polled) {
  const line = `${polled.where}: ${polled.polls} polls, ${polled.removed.length} nodes removed, ${polled.chart} chart mutations, ${polled.draws} canvas draws, blanked ${polled.blanked}, shift ${polled.shift.toFixed(4)}`
  test.info().annotations.push({ type: 'polls', description: line })
  console.log(`steady ${line}${polled.removed.length > 0 ? `\n    removed: ${polled.removed.slice(0, 5).join(' | ')}` : ''}`)
  expect.soft(polled.removed, `content replaced on ${polled.where}`).toEqual([])
  expect.soft(polled.blanked, `content blanked on ${polled.where}`).toBe(false)
  expect.soft(polled.chart, `chart redrawn on ${polled.where}`).toBe(0)
  expect.soft(polled.draws, `canvas redrawn on ${polled.where}`).toBe(0)
}

export interface Changed {
  where: string
  shift: number
  vanished: boolean
}

export async function throughChange(page: Page, where: string, kept: string, act: () => Promise<void>): Promise<Changed> {
  await settle(page)
  await page.evaluate(startWatching, kept)
  await act()
  await settle(page)
  const read = await page.evaluate(() => {
    const steady = window.__steady
    steady.stop?.()
    return {
      shift: steady.shifts.reduce((total, shift) => total + shift.value, 0),
      vanished: (steady.watch as Watch).vanished,
    }
  })
  return { where, ...read }
}

export function reportChange(changed: Changed) {
  const line = `${changed.where}: shown numbers gone while the next were read ${changed.vanished}, shift ${changed.shift.toFixed(4)}`
  test.info().annotations.push({ type: 'change', description: line })
  console.log(`steady ${line}`)
  expect.soft(changed.vanished, `content blanked on ${changed.where}`).toBe(false)
  expect.soft(changed.shift, `layout shift on ${changed.where}`).toBeLessThan(SHIFT_LIMIT)
}
