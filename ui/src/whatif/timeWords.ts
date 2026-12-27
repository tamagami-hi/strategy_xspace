import type { Horizon, Missing, TimeAlone, WhatIfOffer, WhatIfPaise, WhatIfSetting } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { strikeText } from '../format/strike'
import { istDate, istTime } from '../format/time'
import { UNKNOWN } from '../format/unknown'
import { whyMissing } from './reasonWords'

const dayOfMonth = new Intl.DateTimeFormat('en-GB', { timeZone: 'Asia/Kolkata', day: 'numeric', month: 'long' })
const PERCENT = 100
const ONE_POINT = /^1 point (up|down|either way)$/

export interface Taken {
  key: string
  heading: string
  goes: WhatIfPaise
  share: number | null
  detail: string
  good: string
}

export interface Takings {
  rows: Taken[]
  never: string | null
}

export function pointsText(paise: number) {
  const points = strikeText(Math.abs(paise))
  return `${points} ${points === '1' ? 'point' : 'points'}`
}

export function onDay(ts: number) {
  return `on ${dayOfMonth.format(ts)}`
}

function headingOf({ by, by_ts: ts }: Horizon, today: string) {
  const day = istDate(ts) === today ? 'today' : onDay(ts)
  const time = istTime(ts)
  switch (by) {
    case 'close':
      return `By today's close, ${time}`
    case 'next_morning':
      return `By ${time} ${day}`
    case 'expiry':
      return `By the expiry, ${time} ${day}`
    default:
      return `By ${time}`
  }
}

function isWithinExpiry({ by_ts: ts }: Horizon, { day, expiry, closes_ts: closes }: WhatIfSetting) {
  return day === expiry ? ts <= closes : istDate(ts) <= expiry
}

function moves(up: WhatIfPaise, down: WhatIfPaise) {
  const above = up === null ? null : pointsText(up)
  const below = down === null ? null : pointsText(down)
  if (above !== null && above === below) {
    return `${above} either way`
  }
  const both = [above && `${above} up`, below && `${below} down`].filter((each) => each !== null)
  return both.length === 0 ? null : both.join(' or ')
}

type Way = 'up' | 'down'
type Mending = TimeAlone['makes_good'][number]

const WAYS: readonly Way[] = ['up', 'down']

function movedTo(way: Way, found: Mending | undefined) {
  return (way === 'up' ? found?.up_paise : found?.down_paise) ?? null
}

function waysNeverGood(found: readonly (Mending | undefined)[], missing: Missing) {
  const isUnmeasured = found.some((each) => each !== undefined && missing[`makes_good.${each.by}`] !== undefined)
  return isUnmeasured
    ? []
    : WAYS.filter((way) => missing[`makes_good.${way}`] === 'no_such_move' && found.every((each) => each !== undefined && movedTo(way, each) === null))
}

function absentText(way: Way, missing: Missing) {
  return missing[`makes_good.${way}`] === 'no_such_move' ? `no move ${way} does` : `the move ${way} is unknown`
}

function goodText(found: Mending | undefined, never: readonly Way[], missing: Missing) {
  const mends = moves(movedTo('up', found), movedTo('down', found))
  if (found !== undefined && mends === null && missing[`makes_good.${found.by}`] !== undefined) {
    return `The move that makes it good is unknown: ${whyMissing(missing, `makes_good.${found.by}`)}`
  }
  if (found === undefined || (mends === null && never.length === 0)) {
    return 'The move that makes it good is unknown'
  }
  const absent = WAYS.filter((way) => movedTo(way, found) === null && !never.includes(way)).map((way) => absentText(way, missing))
  const made = mends === null ? [] : [`${mends} ${ONE_POINT.test(mends) ? 'makes' : 'make'} it good`]
  return [...made, ...absent].join(', ')
}

export function lotText(paise: number, lot: number | null) {
  return lot === null ? 'lot size unknown' : `${formatRupees(paise * lot)} for a lot of ${lot}`
}

function shareOf(paise: WhatIfPaise, whole: WhatIfPaise) {
  return paise === null || whole === null || whole <= 0 ? null : (paise / whole) * PERCENT
}

function shareText(share: number | null) {
  if (share === null) {
    return 'share of the time value unknown'
  }
  return share === PERCENT ? 'the whole time value' : `${share.toFixed(1)}% of the time value`
}

export function takenBy(time: TimeAlone, setting: WhatIfSetting, lot: number | null): Takings {
  const offered = time.takes
    .filter((each) => isWithinExpiry(each, setting))
    .map((each) => ({ ...each, found: time.makes_good.find(({ by, by_ts: ts }) => by === each.by && ts === each.by_ts) }))
  const never = waysNeverGood(offered.map(({ found }) => found), time.missing)
  const rows = offered.map(({ found, ...each }) => {
    const share = shareOf(each.paise, time.time_value_paise)
    return {
      key: `${each.by} ${each.by_ts}`,
      heading: headingOf(each, setting.day),
      goes: each.paise,
      share,
      detail: each.paise === null ? '' : `${lotText(each.paise, lot)}, ${shareText(share)}`,
      good: goodText(found, never, time.missing),
    }
  })
  return { rows, never: never.length === 0 ? null : `No move ${never.join(' or ')} makes it good.` }
}

export function splitText({ ts, price_paise: price, worth_now_paise: worth, time_value_paise: value }: TimeAlone) {
  if (price === null) {
    return `Its price is unknown at ${istTime(ts)}.`
  }
  if (worth === null || value === null) {
    return `${formatRupees(price)}, its split ${UNKNOWN}.`
  }
  return `${formatRupees(price)} is ${formatRupees(worth)} worth now and ${formatRupees(value)} time value.`
}

export function whyNoTime({ ts, trusted }: TimeAlone, { marks }: WhatIfOffer, { days_left: left }: WhatIfSetting) {
  const now = istTime(ts)
  const part = marks.time_alone.find((each) => each.days_left === left && each.from <= now && now < each.to)
  const when = part === undefined ? 'at this time of day' : `between ${part.from} and ${part.to}`
  return trusted === false
    ? `What time takes ${when} is not shown: on past days it did not fit the real premiums.`
    : `What time takes ${when} is not shown yet: it has not been held against real premiums.`
}
