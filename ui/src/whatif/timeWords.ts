import type { Horizon, Missing, TimeAlone, WhatIfOffer, WhatIfPaise, WhatIfSetting } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { strikeText } from '../format/strike'
import { istDate, istTime } from '../format/time'
import { UNKNOWN } from '../format/unknown'

const dayOfMonth = new Intl.DateTimeFormat('en-GB', { timeZone: 'Asia/Kolkata', day: 'numeric', month: 'long' })
const PERCENT = 100

export interface Taken {
  key: string
  heading: string
  by: string
  goes: WhatIfPaise
  share: number | null
  detail: string
  good: string
  mends: string | null
}

export function pointsText(paise: number) {
  const points = strikeText(Math.abs(paise))
  return `${points} ${points === '1' ? 'point' : 'points'}`
}

function whenOf({ by, by_ts: ts }: Horizon, today: string) {
  const day = istDate(ts) === today ? 'today' : `on ${dayOfMonth.format(ts)}`
  const time = istTime(ts)
  switch (by) {
    case 'close':
      return { heading: `By today's close, ${time}`, by: `by today's close` }
    case 'next_morning':
      return { heading: `By ${time} ${day}`, by: `by ${time} ${day}` }
    case 'expiry':
      return { heading: `By the expiry, ${time} ${day}`, by: 'by the expiry' }
    default:
      return { heading: `By ${time}`, by: `by ${time}` }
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

function noMove(way: 'up' | 'down', missing: Missing) {
  return missing[`makes_good.${way}`] === 'no_such_move' ? `no move ${way} does it` : `the move ${way} is unknown`
}

function goodText(found: { up_paise: WhatIfPaise; down_paise: WhatIfPaise } | undefined, missing: Missing) {
  const { up_paise: up = null, down_paise: down = null } = found ?? {}
  const mends = moves(up, down)
  if (found === undefined || (mends === null && !Object.values(missing).includes('no_such_move'))) {
    return { mends: null, good: 'The move that makes it good is unknown' }
  }
  const absent = [up === null ? noMove('up', missing) : null, down === null ? noMove('down', missing) : null].filter((each) => each !== null)
  return { mends, good: [mends === null ? null : `Made good by ${mends}`, ...absent].filter((each) => each !== null).join('; ') }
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

export function takenBy(time: TimeAlone, setting: WhatIfSetting, lot: number | null): Taken[] {
  return time.takes
    .filter((each) => isWithinExpiry(each, setting))
    .map((each) => {
      const share = shareOf(each.paise, time.time_value_paise)
      const found = time.makes_good.find(({ by, by_ts: ts }) => by === each.by && ts === each.by_ts)
      return {
        key: `${each.by} ${each.by_ts}`,
        ...whenOf(each, setting.day),
        ...goodText(found, time.missing),
        goes: each.paise,
        share,
        detail: each.paise === null ? '' : `${lotText(each.paise, lot)}, ${shareText(share)}`,
      }
    })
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

export function wholeText({ goes, by, mends }: Taken) {
  if (goes === null || goes <= 0) {
    return null
  }
  const mended = mends === null ? '' : `; ${mends} make it good`
  return `${formatRupees(goes)} goes ${by} if the index is then where it is now, after its usual ups and downs${mended}. Whoever sold it keeps it only then.`
}

export function whyNoTime({ ts, trusted }: TimeAlone, { marks }: WhatIfOffer, { days_left: left }: WhatIfSetting) {
  const now = istTime(ts)
  const part = marks.time_alone.find((each) => each.days_left === left && each.from <= now && now < each.to)
  const when = part === undefined ? 'at this time of day' : `between ${part.from} and ${part.to}`
  return trusted === false
    ? `What time takes ${when} is not shown: on past days it did not fit the real premiums.`
    : `What time takes ${when} is not shown yet: it has not been held against real premiums.`
}
