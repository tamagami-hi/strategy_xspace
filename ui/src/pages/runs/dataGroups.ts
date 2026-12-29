import type { DataChoice } from './dataChoice'

export type DataSide = 'seconds' | 'minutes'

export interface DataGroup {
  side: DataSide
  title: string
}

const ALONE: Record<DataSide, string> = { seconds: 'Per second', minutes: 'On minute candles' }

const FIRST: Record<DataSide, string> = {
  seconds: 'Per second: the days the archive holds',
  minutes: 'On minute candles: the days the candles hold',
}

const AFTER: Record<DataSide, string> = {
  seconds: 'Per second: the days only the archive holds',
  minutes: 'On minute candles: the days only the candles hold',
}

const PAIRED: readonly DataGroup[] = [
  { side: 'seconds', title: 'The seconds run: the days the archive holds' },
  { side: 'minutes', title: 'The minutes run: the days the candles hold' },
]

export const OTHER_DAYS: Record<DataSide, string> = {
  seconds: 'Run the days only the candles hold too, on minute candles',
  minutes: 'Run the days only the archive holds too, per second',
}

const OTHER_DAYS_TICKED: Record<DataSide, string> = {
  seconds: 'Ticked: the days the archive lacks run on minute candles, with the candle settings below, and every other day reads seconds.',
  minutes: 'Ticked: the days the candles lack run per second, with the fill settings below, and every other day reads minute candles.',
}

const OTHER_DAYS_UNTICKED: Record<DataSide, string> = {
  seconds: "Not ticked: the run reads the archive's seconds alone. The days only the candles hold are left out, and the result names them.",
  minutes: 'Not ticked: the run reads minute candles alone. The days only the archive holds are left out, and the result names them.',
}

export function otherDaysNote(side: DataSide, ticked: boolean) {
  return (ticked ? OTHER_DAYS_TICKED : OTHER_DAYS_UNTICKED)[side]
}

const FILLS = [
  "a stop, a target or a trail on a leg's own price or on the whole position, unless it is checked at a candle's close only, fills at its level where the price passed it inside the bar, and at the bar's open where that was already past it.",
  "A rule to enter or to leave fills where it became true, if that point can be worked out between two of the bar's four prices.",
  'Every other exit fills at the price at which it was seen.',
  "Every other entry, such as a breakout, a momentum entry, a re-entry or one at a set time, and the exit at a set time fill at the next of the four prices: after a bar's close that is the next bar's open (next_bar_open). There is no delay.",
].join(' ')
export const MINUTES_FILL = `In a minutes run ${FILLS}`
export const CANDLE_DAYS_FILL = `On these days ${FILLS}`

function otherSide(side: DataSide): DataSide {
  return side === 'seconds' ? 'minutes' : 'seconds'
}

export function sideOf(data: DataChoice | null): DataSide | null {
  return data === 'seconds' || data === 'minutes' ? data : null
}

export function isHybrid(data: DataChoice | null, fills: boolean, otherDays: boolean | undefined) {
  return fills && otherDays === true && sideOf(data) !== null
}

export function dataGroups(data: DataChoice | null, hybrid: boolean): readonly DataGroup[] {
  if (data === 'both') {
    return PAIRED
  }
  const side = sideOf(data)
  if (side === null) {
    return []
  }
  if (!hybrid) {
    return [{ side, title: ALONE[side] }]
  }
  return [
    { side, title: FIRST[side] },
    { side: otherSide(side), title: AFTER[otherSide(side)] },
  ]
}

export interface DataSides {
  seconds: boolean
  minutes: boolean
}

export function sidesRead(data: DataChoice | null, hybrid: boolean): DataSides {
  return { seconds: hybrid || data !== 'minutes', minutes: hybrid || data !== 'seconds' }
}

export function sidesRanged(data: DataChoice | null, hybrid: boolean): DataSides {
  return { seconds: hybrid || data !== 'minutes', minutes: hybrid || data === 'minutes' }
}

export function shows(groups: readonly DataGroup[], side: DataSide) {
  return groups.some((group) => group.side === side)
}

export function candleNote(data: DataChoice | null) {
  return data === 'seconds' ? CANDLE_DAYS_FILL : MINUTES_FILL
}
