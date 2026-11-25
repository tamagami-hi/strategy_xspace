import type { InstrumentEntry, Reason, UnderlyingEntry } from '../api/types'
import { counted } from '../format/counts'
import type { LegInstrument } from './draft'

const LEG_INSTRUMENTS: readonly (readonly [LegInstrument, InstrumentEntry['instrument'], string])[] = [
  ['option', 'options', 'options'],
  ['future', 'futures', 'futures'],
  ['equity', 'equity', 'equity'],
]

function messages(reasons: Reason[] | undefined) {
  return (reasons ?? []).map((reason) => reason.message)
}

export function reasonsOf(entry: UnderlyingEntry) {
  const own = entry.instruments.flatMap((each) => messages(each.reasons))
  return [...new Set([...messages(entry.reasons), ...own])]
}

export function instrumentText(each: InstrumentEntry) {
  const name = each.canonical === false ? `${each.instrument} in ${each.source}` : each.instrument
  if (each.days === 0) {
    return `${name}, no days`
  }
  const trusted = each.trusted_days === undefined ? '' : `, ${each.trusted_days} trusted`
  return `${name} ${each.first_date} to ${each.last_date}, ${counted(each.days, 'days')}${trusted}`
}

export function untrustedText(days: string[]) {
  if (days.length === 0) {
    return ''
  }
  return `${counted(days.length, 'untrusted days')}, ${days[0]} to ${days[days.length - 1]}`
}

export function legInstruments(entry: UnderlyingEntry | undefined, current: LegInstrument) {
  const known = LEG_INSTRUMENTS.flatMap(([value, name]) => {
    const found = entry?.instruments.find((each) => each.instrument === name)
    return found ? [[value, value, found.backtestable !== true] as const] : []
  })
  return known.some(([value]) => value === current) ? known : [[current, current, entry !== undefined] as const, ...known]
}

export function missingInstrument(entry: UnderlyingEntry | undefined, current: LegInstrument) {
  const name = LEG_INSTRUMENTS.find(([value]) => value === current)
  if (!entry || !name || entry.instruments.some((each) => each.instrument === name[1])) {
    return null
  }
  return `${entry.name} has no ${name[2]}: choose what this leg trades.`
}
