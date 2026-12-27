import type { DaySource } from '../../api/types/replay'
import type { WhatIfOffer } from '../../api/types/whatif'
import type { Question } from '../../whatif/address'
import { refusedWords } from '../../whatif/words'

const HELD_ALONE: Record<DaySource | 'none', string> = {
  none: 'What if holds no data of that day',
  candles: 'held by the minute alone',
  seconds: 'held by the second alone',
}

export interface StartDay {
  date: string
  refused: string | null
}

export function sourcesOn({ days }: WhatIfOffer, date: string): DaySource[] {
  return [...(days.minutes.includes(date) ? (['candles'] as const) : []), ...(days.seconds.includes(date) ? (['seconds'] as const) : [])]
}

export function isLocked({ refused }: WhatIfOffer, date: string) {
  return refused.some((each) => each.day === date && each.reason === 'locked')
}

export function whyRefused(offer: WhatIfOffer, date: string, source?: DaySource): string | null {
  const named = offer.refused.find((each) => each.day === date)
  if (named !== undefined) {
    return refusedWords(named.reason)
  }
  if (offer.first_day !== null && date < offer.first_day) {
    return refusedWords('before_the_rule')
  }
  const held = sourcesOn(offer, date)
  const isHeld = source === undefined ? held.length > 0 : held.includes(source)
  return isHeld ? null : HELD_ALONE[held.at(0) ?? 'none']
}

export function startDays(offer: WhatIfOffer, source: DaySource): StartDay[] {
  const held = new Set([...offer.days.minutes, ...offer.days.seconds, ...offer.refused.map((each) => each.day)])
  return [...held].toSorted((left, right) => right.localeCompare(left)).map((date) => ({ date, refused: whyRefused(offer, date, source) }))
}

export function whyNoStart(offer: WhatIfOffer, { date, minute, source }: Pick<Question, 'date' | 'minute' | 'source'>): string | null {
  if (date === '') {
    return 'Choose a day first.'
  }
  const refused = whyRefused(offer, date, source)
  if (refused !== null) {
    return `${date} cannot be started: ${refused}.`
  }
  const { first, last } = offer.starts
  return minute < first || minute > last ? `A start lies between ${first} and ${last}.` : null
}
