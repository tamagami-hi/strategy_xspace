import type { DaySource } from '../../api/types/replay'
import type { WhatIfOffer } from '../../api/types/whatif'
import type { Question } from '../../whatif/address'
import { refusedWords } from '../../whatif/words'

const NOT_HELD = 'What if holds no data of that day'

export interface StartDay {
  date: string
  refused: string | null
}

export function sourcesOn({ days }: WhatIfOffer, date: string): DaySource[] {
  return [...(days.minutes.includes(date) ? (['candles'] as const) : []), ...(days.seconds.includes(date) ? (['seconds'] as const) : [])]
}

export function whyRefused(offer: WhatIfOffer, date: string): string | null {
  const named = offer.refused.find((each) => each.day === date)
  if (named !== undefined) {
    return refusedWords(named.reason)
  }
  if (offer.first_day !== null && date < offer.first_day) {
    return refusedWords('before_the_rule')
  }
  return sourcesOn(offer, date).length === 0 ? NOT_HELD : null
}

export function startDays(offer: WhatIfOffer): StartDay[] {
  const held = new Set([...offer.days.minutes, ...offer.days.seconds, ...offer.refused.map((each) => each.day)])
  return [...held].toSorted((left, right) => right.localeCompare(left)).map((date) => ({ date, refused: whyRefused(offer, date) }))
}

export function whyNoStart(offer: WhatIfOffer, { date, minute }: Pick<Question, 'date' | 'minute'>): string | null {
  if (date === '') {
    return 'Choose a day first.'
  }
  const refused = whyRefused(offer, date)
  if (refused !== null) {
    return `${date} cannot be started: ${refused}.`
  }
  const { first, last } = offer.starts
  return minute < first || minute > last ? `A start lies between ${first} and ${last}.` : null
}
