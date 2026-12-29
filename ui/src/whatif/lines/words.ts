import type { AddedLine, DayRefusedReason, PathLineName, WhatIfOffer, WhatIfRefusedReason } from '../../api/types/whatif'
import { strikeText } from '../../format/strike'
import { istTime } from '../../format/time'

export type NamedDay = WhatIfOffer['named_days'][number]
export type LineKind = AddedLine['kind']

export const DRAWN_LINES: readonly (readonly [PathLineName, string, string])[] = [
  ['lower', 'Lower extreme', 'the path nearest the lower edge'],
  ['normal', 'Normal', 'the path nearest the middle'],
  ['upper', 'Upper extreme', 'the path nearest the upper edge'],
]
export const ONE_PAST_DAY = "Each line is one past day, brought to today's size, so two days can show the same line."
export const KINDS: readonly (readonly [LineKind, string])[] = [
  ['ordinary', 'An ordinary day'],
  ['target', 'A target'],
  ['move', 'A move by the close'],
  ['day', 'A named extreme day'],
]
export const ORDINARY: readonly (readonly [number, string])[] = [
  [1, 'falls clearly'],
  [3, 'falls a little'],
  [5, 'stays'],
  [7, 'rises a little'],
  [9, 'rises clearly'],
]
export const MOVES: readonly number[] = [-8, -5, -3, 3, 5, 8]
export const PUSHED = 'Hardly any drawn path gets there. This one is pushed.'
export const ONE_REAL_DAY = 'One real day, not a likelihood.'
export const DAY_REASONS: Record<DayRefusedReason, string> = {
  before_the_rule: 'no rule made only from earlier days exists',
  locked: 'kept unseen until the tool has been tested on it',
  other_expiry: 'a day of another expiry kind the tool does not price',
  unread: 'its data could not be read',
}

const LINE_REFUSED: Partial<Record<WhatIfRefusedReason, string>> = {
  line_out_of_reach: 'No path can be made to go there, so the line was not added.',
  day_after_the_start: 'That day came after this one, so the line was not added.',
}
const dayName = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' })

export function dayText(date: string) {
  return dayName.format(Date.parse(`${date}T00:00:00Z`))
}

export function moveWords(percent: number) {
  return `${percent < 0 ? 'falls' : 'rises'} ${Math.abs(percent)}% by the close`
}

function namedWords({ date, sized, gap }: Extract<AddedLine, { kind: 'day' }>, named: readonly NamedDay[]) {
  const known = named.find(({ day }) => day === date)
  return [
    `as on ${dayText(date)}${known === undefined ? '' : ` (${known.words})`}`,
    sized ? 'sized to today by India VIX' : 'at its own size',
    ...(gap ? ['its opening gap first'] : []),
  ].join(', ')
}

export function addedWords(line: AddedLine, named: readonly NamedDay[]) {
  switch (line.kind) {
    case 'ordinary':
      return `an ordinary day that ${ORDINARY.find(([which]) => which === line.which)?.[1] ?? 'is drawn as asked'}`
    case 'target':
      return `reaches ${strikeText(line.level_paise)} by ${istTime(line.at_ts)}`
    case 'move':
      return moveWords(line.percent)
    default:
      return namedWords(line, named)
  }
}

export function lineRefusedWords(reason: WhatIfRefusedReason | null) {
  return reason === null ? null : (LINE_REFUSED[reason] ?? null)
}
