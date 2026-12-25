import { formatRupees } from '../../format/rupees'

const PAISE_PER_RUPEE = 100
const PERCENT = 100
const PAISE_PART = /\.\d\d$/

export const FROM_THE_START = 'the first day'

const day = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', timeZone: 'UTC' })
const shortDay = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' })
const month = new Intl.DateTimeFormat('en-GB', { month: 'long', timeZone: 'UTC' })

export function atDate(date: string) {
  return Date.parse(`${date}T00:00:00Z`)
}

export function wholeRupees(paise: number) {
  return formatRupees(Math.round(paise / PAISE_PER_RUPEE) * PAISE_PER_RUPEE).replace(PAISE_PART, '')
}

export function percentOf(share: number, places = 1) {
  return `${(share * PERCENT).toFixed(places)}%`
}

export function chanceOf(share: number) {
  const whole = Math.round(share * PERCENT)
  if (whole >= PERCENT) {
    return 'over 99%'
  }
  return whole <= 0 ? 'under 1%' : `${whole}%`
}

export function dayName(date: string, withYear = false) {
  const name = day.format(atDate(date))
  return withYear ? `${name} ${date.slice(0, 4)}` : name
}

export function shortDayName(date: string, withYear = false) {
  const name = shortDay.format(atDate(date)).replace('Sept', 'Sep')
  return withYear ? `${name} ${date.slice(0, 4)}` : name
}

export function monthName(at: number) {
  return month.format(at)
}

export function sentence(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function numberIn(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value)
}
