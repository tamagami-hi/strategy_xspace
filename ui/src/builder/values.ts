export interface ParamRef {
  param: string
}

const PARAM_MARK = '='

export function seconds(time: string) {
  return /^\d\d:\d\d$/.test(time) ? `${time}:00` : time
}

export function number(text: string): number | string | null {
  const trimmed = text.trim()
  if (trimmed === '') {
    return null
  }
  const value = Number(trimmed)
  return Number.isFinite(value) ? value : trimmed
}

const DECIMAL = /^(\d+)(?:\.(\d+))?$/
const PERCENT_PLACES = 2

export function fractionOfPercent(text: string): number | string | null {
  const trimmed = text.trim()
  if (trimmed === '') {
    return null
  }
  const found = DECIMAL.exec(trimmed)
  if (!found) {
    return trimmed
  }
  const [, whole, fraction = ''] = found
  const padded = whole.padStart(PERCENT_PLACES + 1, '0')
  const cut = padded.length - PERCENT_PLACES
  return Number(`${padded.slice(0, cut)}.${padded.slice(cut)}${fraction}`)
}

export function percentOfFraction(stored: unknown) {
  const found = DECIMAL.exec(String(stored))
  if (!found) {
    return ''
  }
  const [, whole, fraction = ''] = found
  const padded = fraction.padEnd(PERCENT_PLACES, '0')
  const left = `${whole}${padded.slice(0, PERCENT_PLACES)}`.replace(/^0+(?=\d)/, '')
  const right = padded.slice(PERCENT_PLACES)
  return right === '' ? left : `${left}.${right}`
}

export function words(text: string) {
  return text.split(/[\s,]+/).filter((word) => word !== '')
}

const DATE = /^(\d{4})-(\d{2})-(\d{2})$/

function isDate(text: string) {
  const found = DATE.exec(text)
  if (!found) {
    return false
  }
  const [year, month, day] = found.slice(1).map(Number)
  const date = new Date(Date.UTC(year, month - 1, day))
  return date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
}

export function notDates(text: string) {
  return words(text).filter((word) => !isDate(word))
}

const RUPEES = /^(-?)(\d+)(?:\.(\d{1,2}))?$/

export function paise(rupees: string): number | string | null {
  const trimmed = rupees.trim()
  if (trimmed === '') {
    return null
  }
  const found = RUPEES.exec(trimmed)
  if (!found) {
    return trimmed
  }
  const [, sign, whole, fraction = ''] = found
  const value = Number(whole) * 100 + Number(fraction.padEnd(2, '0'))
  return sign === '-' ? -value : value
}

export function bound(name: string) {
  return `${PARAM_MARK}${name}`
}

export function boundName(text: string) {
  return text.startsWith(PARAM_MARK) && text.length > PARAM_MARK.length ? text.slice(PARAM_MARK.length) : null
}

function orParam<Value>(text: string, read: (text: string) => Value): Value | ParamRef {
  const name = boundName(text)
  return name === null ? read(text) : { param: name }
}

export function numberOr(text: string) {
  return orParam(text, number)
}

export function paiseOr(text: string) {
  return orParam(text, paise)
}

export function timeOr(text: string) {
  return orParam(text, seconds)
}

export function spanOr(text: string) {
  return orParam(text.trim(), (span) => span)
}

export function isBlank(...texts: string[]) {
  return texts.every((text) => text.trim() === '')
}
