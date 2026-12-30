import { act, screen, within } from '@testing-library/react'
import { vi } from 'vitest'
import type { NewReplay, ReplayState } from '../../../src/api/types/replay'
import type { PictureAnswer, WhatIfAsked, WhatIfOffer, WhatIfSetting, WhatIfState } from '../../../src/api/types/whatif'
import type { Content } from '../../../src/whatif/contents'
import { stubFrames } from '../../replay/fixtures'
import { CATALOGUE, sender } from '../../replay/page'
import { FakeEventSource } from '../../support/fakeEventSource'
import { renderAt } from '../../support/routed'
import { OFFER, PICTURE, SETTING } from '../../whatif/answers'
import { OFF } from '../../whatif/live/statuses'
import { stubIntersections } from '../../whatif/intersection'
import { type Later, type Route, json } from '../admin/serve'

export const KEY = 'strategyspace.whatif'
export const LINK = '/what-if?underlying=NIFTY&date=2021-02-01&minute=09:45'
export const LOOK = { width: 60, style: 'candles' }
const MINUTE = 60_000
const ROUNDS_TO_SETTLE = 3
const OPENS_AT = 'T03:45:00Z'
export const START = Date.parse(`2021-02-01${OPENS_AT}`) + 30 * MINUTE
export const ATM = 1_420_000
const GAP = 5_000
const STRIKES = Array.from({ length: 21 }, (_, at) => ATM + (at - 10) * GAP)
const PICTURES = /^\/api\/v1\/replays\/r1\/what-if\/picture\?of=(.*)$/

export const THE_OFFER: WhatIfOffer = {
  ...OFFER,
  first_day: '2020-01-02',
  days: { minutes: ['2021-01-28', '2021-01-29', '2021-02-01', '2020-12-31'], seconds: ['2021-01-29', '2021-02-02'] },
  expiry_days: ['2021-01-28', '2020-12-31'],
  refused: [{ day: '2021-01-27', reason: 'locked' }, { day: '2019-05-23', reason: 'before_the_rule' }],
}

export const THE_SETTING: WhatIfSetting = {
  ...SETTING,
  seed: 417,
  line: null,
  day: '2021-02-01',
  start_ts: START,
  minute_ts: START,
  strikes: { ...SETTING.strikes, at_the_money_paise: ATM },
}

export function stateAt(minutes: number, whatIf: Partial<WhatIfState> = {}, more: Partial<ReplayState> = {}): ReplayState {
  const ts = START + minutes * MINUTE
  return {
    ts,
    speed: 1,
    playing: false,
    spot_paise: ATM - 140,
    vix_x100: 2325,
    positions: [],
    closed: [],
    pnl: null,
    chain_version: 1,
    what_if: { version: 1, minute_ts: ts, waiting: false, left_out: 0, near: { ts, below: 912, path: 1204 }, refused: null, ...whatIf },
    ...more,
  }
}

export function pictureOf(keys: readonly string[], version = 1, minutes = 0): PictureAnswer {
  return { ...PICTURE, version, minute_ts: START + minutes * MINUTE, charts: keys.map((of) => ({ ...PICTURE.charts[0], of })) }
}

export interface Pictures {
  asked: string[][]
  reply: (keys: string[]) => Response | Promise<Response>
}

export function keep(contents: readonly Content[], more: object = {}) {
  localStorage.setItem(KEY, JSON.stringify({ ...more, charts: contents.map((content) => ({ look: LOOK, ...content })) }))
}

interface Kept {
  layout: string
  bigPart: number
  charts: { kind: string; steps?: number; look: unknown }[]
}

export function remembered() {
  return JSON.parse(localStorage.getItem(KEY) ?? '{}') as Kept
}

export function keptCharts() {
  return remembered().charts.map(({ kind, steps }) => (steps === undefined ? kind : `${kind} ${steps}`))
}

function answers(pictures: Pictures, strays: string[]) {
  const inner = globalThis.fetch
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: string, init?: RequestInit) => {
      const [, keys] = PICTURES.exec(input) ?? []
      if (keys !== undefined) {
        const asked = keys.split(',')
        pictures.asked.push(asked)
        return pictures.reply(asked)
      }
      const response = await inner(input, init)
      if (response.status === 404) {
        strays.push(`${init?.method ?? 'GET'} ${input}`)
      }
      return response
    }),
  )
}

function openedOn(date: string) {
  const first_ts = Date.parse(`${date}${OPENS_AT}`)
  return Response.json({
    replay_id: 'r1',
    grid: { first_ts, last_ts: first_ts + 375 * MINUTE, seconds: 22_500, gaps: [], step_seconds: 60 },
    chain: { expiry: '2021-02-04', strikes: STRIKES },
    source: 'candles',
    candles: { files: [], refused_frames: {}, no_chain: null },
  })
}

function whatIfRoutes(offer: WhatIfOffer): Record<string, Route> {
  return {
    'GET /api/v1/market/underlyings': json(CATALOGUE),
    'GET /api/v1/what-if/offer?underlying=NIFTY': json(offer),
    'GET /api/v1/live/status': json(OFF),
    'GET /api/v1/jobs?status=queued,claimed,running&order=newest&limit=100': json({ items: [], next_cursor: null, total: 0 }),
    'POST /api/v1/replays': (body) => openedOn((body as NewReplay).date),
    'GET /api/v1/replays/r1': json(stateAt(0)),
    'POST /api/v1/replays/r1/control': json({ state: stateAt(0) }),
    'DELETE /api/v1/replays/r1': () => new Response(null, { status: 204 }),
    'PUT /api/v1/replays/r1/what-if': (body) => Response.json({ ...THE_SETTING, seed: (body as WhatIfAsked).seed ?? 417 }),
  }
}

export function visit(path: string, routes: Record<string, Route | Later> = {}, offer = THE_OFFER) {
  const frames = stubFrames()
  const screens = stubIntersections()
  const pictures: Pictures = { asked: [], reply: (keys) => Response.json(pictureOf(keys)) }
  const strays: string[] = []
  const rendered = renderAt(path, { ...whatIfRoutes(offer), ...routes })
  answers(pictures, strays)
  return { ...rendered, frames, screens, pictures, strays }
}

function newestStream() {
  const found = FakeEventSource.opened.findLast((each) => each.url === '/api/v1/replays/r1/stream')
  if (found === undefined) {
    throw new Error('no stream was opened')
  }
  return found
}

export async function settle() {
  for (let round = 0; round < ROUNDS_TO_SETTLE; round += 1) {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
  }
}

export async function begun(visited: ReturnType<typeof visit>) {
  await screen.findAllByRole('region', { name: /^Chart 1 of/ })
  const stream = newestStream()
  const send = sender(stream, visited.frames)
  const say = async (state: ReplayState) => {
    send(['state', state])
    await settle()
  }
  return { ...visited, stream, send, say }
}

export function start(routes: Record<string, Route | Later> = {}, path = LINK) {
  return begun(visit(path, routes))
}

export async function startAndDraw(routes: Record<string, Route | Later> = {}, path = LINK) {
  const started = await start(routes, path)
  await started.say(stateAt(0))
  return started
}

function charts() {
  return screen.getAllByRole('region', { name: /^Chart \d/ })
}

function nameOf(chart: HTMLElement) {
  return String(chart.getAttribute('aria-label')).replace(/^Chart \d+ of \d+: /, '')
}

export function names() {
  return charts().map(nameOf)
}

export function bigNames() {
  return charts()
    .filter((each) => each.getAttribute('data-big') === 'true')
    .map(nameOf)
}

export function card(name: string) {
  return within(screen.getByRole('region', { name: new RegExp(`^Chart \\d+ of \\d+: ${name}$`) }))
}

export function drawings() {
  return screen.queryAllByRole('img', { name: /^Drawn: / })
}

export function drawnNames() {
  return drawings().map((each) => String(each.getAttribute('aria-label')).replace('Drawn: ', ''))
}

export function versionsShown() {
  return [...new Set(drawings().map((each) => each.getAttribute('data-picture')))]
}
