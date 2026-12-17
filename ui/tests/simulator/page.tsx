import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { BookLeg, ManualBook, OrderFilled } from '../../src/api/types/book'
import type { Chain } from '../../src/api/types/market'
import type { ReplayState } from '../../src/api/types/replay'
import { type Held, type Route, type Sent, held as holding, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { ATM, FUTURE, GRID, HIGHER, T0, at, state, stubFrames } from '../replay/fixtures'
import { DAY, futuresPath, replayRoutes, sender, streamOf } from '../replay/page'

export function held(): Held & { later: Route } {
  const holder = holding()
  return { ...holder, later: holder.route as unknown as Route }
}

export const SIM_PATH = `/simulator?date=${DAY}&underlying=NIFTY`
export const EXPIRY = '2026-11-03'
export const LOWER = 2_495_000
export const ATM_CE = `OPT:NFO:NIFTY:${EXPIRY}:${ATM}:CE`

const FUTURE_SERIES = `/api/v1/market/series?key=${encodeURIComponent(FUTURE.key)}&date=${DAY}&fields=ltp&from_ts=${T0}&to_ts=${GRID.last_ts + 999}`
export const WITH_FUTURE: Record<string, Route> = {
  [`GET ${futuresPath('NIFTY')}`]: json({ items: [FUTURE], next_cursor: null, total: 1 }),
  [`GET ${FUTURE_SERIES}`]: json({ rows: [0, 30, 90].map((seconds) => ({ ts: at(seconds), ltp: 2_512_000 + seconds * 100 })), gaps: [] }),
}

export function chainAt(seconds: number, overrides: Partial<Chain> = {}): Chain {
  const side = (strike: number, kind: 'CE' | 'PE', ltp: number | null) => ({
    key: `OPT:NFO:NIFTY:${EXPIRY}:${strike}:${kind}`,
    ltp_paise: ltp,
    bid_paise: ltp === null ? null : ltp - 5,
    ask_paise: ltp === null ? null : ltp + 5,
    oi: 1000,
    volume: 10,
    iv: 0.12,
    delta: 0.5,
  })
  return {
    ts: at(seconds),
    spot_paise: ATM + 1_000,
    vix_x100: 1425,
    expiry: EXPIRY,
    forward_paise: ATM + 2_000,
    risk_free_rate_ppb: 65_000_000,
    strikes: [
      { strike_paise: LOWER, ce: side(LOWER, 'CE', 13_000), pe: side(LOWER, 'PE', 7_000) },
      { strike_paise: ATM, ce: side(ATM, 'CE', 10_170), pe: side(ATM, 'PE', 9_870) },
      { strike_paise: HIGHER, ce: side(HIGHER, 'CE', 8_000), pe: side(HIGHER, 'PE', 12_500) },
    ],
    ...overrides,
  }
}

export function emptyBook(seconds: number): ManualBook {
  return { ts: at(seconds), legs: [], realised_paise: 0, unrealised_paise: 0, total_paise: 0, refused: [], charges: null }
}

export function leg(overrides: Partial<BookLeg> = {}): BookLeg {
  return {
    id: 1,
    instrument: { key: ATM_CE, underlying: 'NIFTY', kind: 'CE', expiry: EXPIRY, strike_paise: ATM },
    key: ATM_CE,
    side: 'sell',
    lots: 1,
    entered_lots: 1,
    lot_size: 65,
    lot_size_verified: true,
    quantity: 65,
    entry_paise: 10_170,
    entry_ts: at(60),
    ltp_paise: 9_000,
    mtm_paise: 76_050,
    exits: [],
    realised_paise: 0,
    ...overrides,
  }
}

export function bookOf(seconds: number, legs: BookLeg[], figures: Partial<ManualBook> = {}): ManualBook {
  const unrealised = legs.reduce((sum, each) => sum + (each.mtm_paise ?? 0), 0)
  return { ts: at(seconds), legs, realised_paise: 0, unrealised_paise: unrealised, total_paise: unrealised, refused: [], charges: null, ...figures }
}

export function simState(seconds: number, book: ManualBook = emptyBook(seconds), overrides: Partial<ReplayState> = {}): ReplayState {
  return state(seconds, {
    playing: false,
    speed: 1,
    book,
    pnl: { realised_paise: book.realised_paise, unrealised_paise: book.unrealised_paise, charges_paise: null, slippage_paise: 0, slippage_pct_paise: null },
    ...overrides,
  })
}

export function filled(book: ManualBook, overrides: Partial<OrderFilled> = {}): OrderFilled {
  return {
    ts: book.ts,
    price_ts: book.ts,
    price_age_seconds: 0,
    price_warning: null,
    instrument: { key: ATM_CE, underlying: 'NIFTY', kind: 'CE', expiry: EXPIRY, strike_paise: ATM },
    key: ATM_CE,
    side: 'buy',
    lots: 1,
    quantity: 65,
    price_paise: 10_170,
    closed: [],
    opened_leg: 1,
    book,
    ...overrides,
  }
}

export function chainPath(ts: number) {
  return `/api/v1/replays/r1/chain?ts=${ts}`
}

export function simRoutes(overrides: Record<string, Route> = {}): Record<string, Route> {
  return replayRoutes({
    [`GET ${chainPath(T0)}`]: json(chainAt(0)),
    'GET /api/v1/replays/r1': json(simState(0)),
    ...overrides,
  })
}

function ordersSent(sent: Sent[]) {
  return sent.filter((each) => each.method === 'POST' && each.path.endsWith('/orders')).map((each) => each.body as Record<string, unknown>)
}

export function orders(sent: Sent[]) {
  return ordersSent(sent).map(({ key: _key, ...order }) => order)
}

export function orderKeys(sent: Sent[]) {
  return ordersSent(sent).map((order) => order.key)
}

export async function pressOpen() {
  await userEvent.click(await screen.findByRole('button', { name: 'Open the day' }))
}

export async function simulate(routes: Record<string, Route> = simRoutes(), first: ReplayState | null = simState(0), path = SIM_PATH) {
  const frames = stubFrames()
  const rendered = renderAt(path, routes)
  await screen.findByRole('option', { name: /2026-10-29/ })
  await pressOpen()
  await screen.findByRole('status', { name: 'Opening the day' })
  const stream = streamOf()
  const send = sender(stream, frames)
  if (first !== null) {
    send(['state', first])
    await screen.findByRole('tablist', { name: 'The book' })
  }
  return { ...rendered, stream, send, frames }
}
