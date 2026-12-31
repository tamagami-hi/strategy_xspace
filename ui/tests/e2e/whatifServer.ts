import type { Page, Route } from '@playwright/test'
import type { LiveStatus } from '../../src/api/types/live'
import type { NewReplay, ReplayControl } from '../../src/api/types/replay'
import type { WhatIfAsked } from '../../src/api/types/whatif'
import { MadeDay, PAST_DAY, THE_OFFER } from './whatifDay'

const REPLAY = '/api/v1/replays/made'
const LIVE_MINUTE = 42

export const LIVE_OFF: LiveStatus = {
  warnings: [],
  now_ts: 0,
  date: PAST_DAY,
  state: 'off',
  opens_ts: null,
  closes_ts: null,
  missing_settings: ['SSP_LIVE_TOKEN_URL', 'SSP_LIVE_KITE_API_KEY'],
  unusable_settings: [],
  waiting_for: null,
  expected_ts: null,
  reason: null,
  since_ts: null,
  last_price: null,
  underlyings: [],
  snapshots: [],
}

declare global {
  interface Window {
    madeStream?: (state: unknown) => void
  }
}

function speakThroughThePage() {
  const Real = window.EventSource
  class Made extends EventTarget {
    readyState = 1
    onopen: (() => void) | null = null
    onerror: (() => void) | null = null
    constructor() {
      super()
      window.madeStream = (state) => this.dispatchEvent(new MessageEvent('state', { data: JSON.stringify(state) }))
      setTimeout(() => this.onopen?.(), 0)
    }
    close() {
      this.readyState = 2
      window.madeStream = undefined
    }
  }
  window.EventSource = new Proxy(Real, {
    construct: (_, [path]: [string]) => (/\/replays\/made\/stream$/.test(path) ? new Made() : new Real(path)),
  })
}

export class MadeServer {
  day = new MadeDay()
  live = LIVE_OFF
  offer = THE_OFFER
  readonly asked: string[] = []

  private readonly page: Page

  constructor(page: Page) {
    this.page = page
  }

  async answers() {
    await this.page.addInitScript(speakThroughThePage)
    await this.page.route(/\/api\/v1\/(what-if|live|replays)(\/|\?|$)/, (route) => this.answer(route))
  }

  async tell() {
    await this.page.evaluate((state) => window.madeStream?.(state), this.day.state())
  }

  async goOn(minutes: number) {
    for (let each = 0; each < minutes; each += 1) {
      this.day.goTo(this.day.at(this.day.minute + 1))
      await this.tell()
    }
  }

  count(what: RegExp) {
    return this.asked.filter((each) => what.test(each)).length
  }

  private opened(asked: NewReplay) {
    if (asked.source !== 'live') {
      this.day = new MadeDay(asked.date)
      return this.day.opened(asked)
    }
    const isStarted = this.day.date === asked.date
    if (!isStarted) {
      this.day = new MadeDay(asked.date, LIVE_MINUTE)
    }
    return this.day.opened(asked, { snapshot: this.live.state === 'closed', what_if: isStarted ? this.day.setting() : null })
  }

  private async control(control: ReplayControl) {
    if (control.action === 'seek') {
      this.day.goTo(control.ts)
      this.day.keptAt = this.count(/\/what-if$/) === 0 ? this.day.minute : this.day.keptAt
    }
    this.day.playing = control.action === 'play' || (control.action !== 'pause' && this.day.playing)
    await this.tell()
    return { state: this.day.state() }
  }

  private async answer(route: Route) {
    const request = route.request()
    const url = new URL(request.url())
    const [path, about] = [url.pathname, url.searchParams]
    const method = request.method()
    this.asked.push(`${method} ${path}${url.search}`)
    const body = method === 'GET' || method === 'DELETE' ? null : (request.postDataJSON() as unknown)
    const said = await this.found(`${method} ${path.replace(REPLAY, 'made')}`, about, body)
    if (said === undefined) {
      await route.fulfill({ status: 404, json: { error: { code: 'not_found', message: `nothing answers ${method} ${path}`, details: [] } } })
      return
    }
    await route.fulfill(said === null ? { status: 204 } : { json: said })
  }

  private async found(asked: string, about: URLSearchParams, body: unknown): Promise<unknown> {
    const { day } = this
    switch (asked) {
      case 'GET /api/v1/what-if/offer':
        return { ...this.offer, underlying: about.get('underlying') }
      case 'GET /api/v1/live/status':
        return this.live
      case 'GET /api/v1/live/chain':
        return day.liveChain(about.get('underlying') ?? '')
      case 'POST /api/v1/replays':
        return this.opened(body as NewReplay)
      case 'DELETE made':
        return null
      case 'GET made':
        return day.state()
      case 'POST made/control':
        return this.control(body as ReplayControl)
      case 'PUT made/what-if':
        day.seed = (body as WhatIfAsked).seed ?? day.seed
        await this.tell()
        return day.setting()
      case 'PUT made/what-if/kept':
        day.keptAt = day.minute
        return { version: day.minute, since_ts: day.at(day.minute) }
      case 'GET made/what-if/picture':
        return day.picture((about.get('of') ?? '').split(','))
      case 'GET made/what-if/chain':
        return day.chain(Number(about.get('ts')))
      case 'GET made/what-if/reading':
        return day.reading(Number(about.get('ts')), about.get('contract') ?? '')
      case 'GET made/what-if/real':
        return day.series(about.get('of') ?? '', this.live.state !== 'live')
      case 'GET made/what-if/table':
        return day.table(about)
      case 'GET made/series':
        return day.series(about.get('of') ?? 'spot', this.live.state !== 'live')
      default:
        return undefined
    }
  }
}
