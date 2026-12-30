import { istDate } from '../../format/time'

export type Side = 'straddle' | 'ce' | 'pe'
export type Shows = 'worth' | 'change' | 'buyer' | 'seller'
export type Down = 'time' | 'volatility'
export type Figure = 'index' | 'price' | 'at' | 'wanted'
export type Typed = Partial<Record<Figure, string>>

export interface Card {
  id: number
  side: Side
  strike: number
  isOpen: boolean
  down: Down
  later: number
  step: number
  show: Shows
  hasChoices: boolean
  goes: { percent: string; within: number } | null
  typed: Typed
  pressed: readonly [number, number]
}

export type Wrong = Figure | 'percent'
export type Asked = { path: string } | { wrong: Wrong }

export const STEPS = [5_000, 10_000, 20_000] as const
export const WITHIN = [15, 30, 60, 120] as const
export const LATER = [0, 30, 60, 120] as const
export const FIRST_PRESSED = { time: [3, 0], volatility: [4, 0] } as const
export const FIRST_GOAL = { percent: '20', within: 60 } as const

const PAISE_PER_RUPEE = 100
const LEAST_PAISE = 5
const PERCENT = 100
const LEAST_PERCENT = 1
const MOST_PERCENT = 500
const CLOCK = /^(\d\d):(\d\d)$/
const IST = '+05:30'
const FIRST_MINUTE = 556
const LAST_MINUTE = 929
const MINUTES_PER_HOUR = 60

export function newCard(id: number, side: Side, strike: number): Card {
  return {
    id,
    side,
    strike,
    isOpen: true,
    down: 'time',
    later: 0,
    step: STEPS[1],
    show: 'worth',
    hasChoices: false,
    goes: null,
    typed: {},
    pressed: FIRST_PRESSED.time,
  }
}

export function nearestStrike(strikes: readonly number[], index: number) {
  return strikes.reduce((near, each) => (Math.abs(each - index) < Math.abs(near - index) ? each : near), strikes[0])
}

export function isTyped({ typed }: Card) {
  return Object.values(typed).some((each) => each.trim() !== '')
}

function paiseOf(text: string) {
  const paise = Math.round(Number(text) * PAISE_PER_RUPEE)
  return Number.isFinite(paise) && paise >= LEAST_PAISE ? paise : null
}

function tsOf(text: string, dayTs: number) {
  const [, hours, minutes] = CLOCK.exec(text) ?? []
  const minute = Number(hours) * MINUTES_PER_HOUR + Number(minutes)
  return minute >= FIRST_MINUTE && minute <= LAST_MINUTE ? Date.parse(`${istDate(dayTs)}T${text}:00${IST}`) : null
}

function figureOf(figure: Figure, text: string, dayTs: number) {
  return figure === 'at' ? tsOf(text, dayTs) : paiseOf(text)
}

const FIGURES: readonly Figure[] = ['index', 'price', 'at', 'wanted']

export function askedOf(card: Card, { replay, version, dayTs }: { replay: string; version: number; dayTs: number }): Asked {
  const { side, strike, step, down, later, goes, typed } = card
  const query = new URLSearchParams({ contract: `${side}:${strike}`, step: String(step), version: String(version) })
  for (const figure of FIGURES) {
    const text = typed[figure]?.trim() ?? ''
    if (text !== '') {
      const value = figureOf(figure, text, dayTs)
      if (value === null) {
        return { wrong: figure }
      }
      query.set(figure, String(value))
    }
  }
  if (down === 'volatility') {
    query.set('side', down)
    query.set('later', String(later))
  } else if (goes !== null) {
    const percent = Number(goes.percent)
    if (!(percent >= LEAST_PERCENT && percent <= MOST_PERCENT)) {
      return { wrong: 'percent' }
    }
    query.set('volatility', String(percent / PERCENT))
    query.set('within', String(goes.within))
  }
  return { path: `/api/v1/replays/${replay}/what-if/table?${query}` }
}
