import type { DteBasis } from '../../api/types'
import type { PositionRow } from '../../api/types/positions'
import { reasonName } from '../../format/reasons'
import { UNKNOWN } from '../../format/unknown'
import { expiryName } from '../summary/expiryName'
import { atDate, monthName } from '../summary/words'

const HOURS = 24
const WEEKDAYS: Record<string, string> = {
  mon: 'Monday',
  tue: 'Tuesday',
  wed: 'Wednesday',
  thu: 'Thursday',
  fri: 'Friday',
  sat: 'Saturday',
  sun: 'Sunday',
}
const QUARTERS: Record<string, string> = {
  '0-25': 'Lowest quarter',
  '25-50': 'Second quarter',
  '50-75': 'Third quarter',
  '75-100': 'Highest quarter',
}
const NAMES: Record<string, Record<string, string>> = {
  gap_size: { small: 'Small gap', mid: 'Middling gap', large: 'Large gap' },
  event_day: { event: 'Event day', none: 'No event' },
  day_shape: { range: 'Stayed in a range', mixed: 'In between', trend: 'Trended' },
  terciles: { low: 'Calm', mid: 'Middle', high: 'Wild' },
  vix_percentile: QUARTERS,
  iv_minus_realised: QUARTERS,
}

function sentence(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function closedBy(reasons: readonly string[]) {
  return sentence(reasons.map(reasonName).join(', then '))
}

function hourName(key: string) {
  const hour = Number(key)
  return `${hour}:00 to ${(hour + 1) % HOURS}:00`
}

export function tradedOn({ dte, legs: [first] }: Pick<PositionRow, 'dte' | 'legs'>, basis: DteBasis | undefined) {
  if (dte !== null) {
    return expiryName(String(dte), basis)
  }
  return first.expiry === null ? 'no expiry' : UNKNOWN
}

export function bucketName(question: string, key: string, basis?: DteBasis) {
  if (key === UNKNOWN) {
    return question === 'dte' ? expiryName(key, basis) : 'Unknown'
  }
  if (question === 'dte') {
    return expiryName(key, basis)
  }
  if (question === 'weekday') {
    return WEEKDAYS[key.slice(0, 3).toLowerCase()] ?? key
  }
  if (question === 'month') {
    return `${monthName(atDate(`${key}-01`))} ${key.slice(0, 4)}`
  }
  if (question === 'hour') {
    return key.includes(':') ? key : hourName(key)
  }
  if (question === 'exit_reason') {
    return closedBy(key.split('+'))
  }
  if (question === 'leg') {
    return `Leg ${key}`
  }
  return NAMES[question]?.[key] ?? sentence(key)
}
