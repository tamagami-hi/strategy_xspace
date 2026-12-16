import type { Instrument, InstrumentKind, KeyExchange } from '../api/types/replay'

const CASH: readonly KeyExchange[] = ['NSE', 'BSE']
const DERIVATIVES: readonly KeyExchange[] = ['NFO', 'BFO']
const FIELDS: Record<InstrumentKind, number> = { IDX: 3, EQ: 3, FUT: 4, SFUT: 4, OPT: 6, SOPT: 6 }
const MOST_NAME_BYTES = 15
const MOST_STRIKE = 4_294_967_295
const DAY = /^(\d{4})-(\d{2})-(\d{2})$/
const STRIKE = /^[1-9]\d*$/

function isKind(text: string): text is InstrumentKind {
  return Object.hasOwn(FIELDS, text)
}

function exchangeOf(text: string, derivative: boolean): KeyExchange | null {
  return (derivative ? DERIVATIVES : CASH).find((exchange) => exchange === text) ?? null
}

function dateOf(text: string): string | null {
  const parts = DAY.exec(text)
  if (parts === null) {
    return null
  }
  const [year, month, day] = parts.slice(1).map(Number)
  const date = new Date(Date.UTC(year, month - 1, day))
  const real = date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
  return real ? text : null
}

function strikeOf(text: string): number | null {
  const strike = STRIKE.test(text) ? Number(text) : null
  return strike !== null && strike <= MOST_STRIKE ? strike : null
}

function named(text: string) {
  const bytes = new TextEncoder().encode(text).length
  return bytes > 0 && bytes <= MOST_NAME_BYTES && !text.includes('\0')
}

export function parseKey(text: string): Instrument | null {
  const fields = text.split(':')
  const [kind, exchange, underlying] = fields
  if (!isKind(kind) || fields.length !== FIELDS[kind] || !named(underlying)) {
    return null
  }
  const derivative = fields.length > 3
  const venue = exchangeOf(exchange, derivative)
  if (venue === null) {
    return null
  }
  const expiry = derivative ? dateOf(fields[3]) : null
  const option = fields.length === 6
  const strike = option ? strikeOf(fields[4]) : null
  const side = option ? fields[5] : null
  if ((derivative && expiry === null) || (option && (strike === null || (side !== 'CE' && side !== 'PE')))) {
    return null
  }
  return {
    key: text,
    kind,
    exchange: venue,
    underlying,
    expiry,
    strike_paise: strike,
    option_type: side,
    first_date: null,
    last_date: null,
  }
}
