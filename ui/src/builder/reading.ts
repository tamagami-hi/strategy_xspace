import { bound } from './values'

export type Json = Record<string, unknown>

export function record(value: unknown): Json {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Json) : {}
}

export function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : []
}

export function strings(value: unknown) {
  return list(value).filter((each) => typeof each === 'string')
}

function paramName(value: unknown) {
  const { param } = record(value)
  return typeof param === 'string' ? param : null
}

export function rupeesText(paise: number) {
  const absolute = Math.abs(paise)
  const fraction = String(absolute % 100)
    .padStart(2, '0')
    .replace(/0+$/, '')
  const whole = `${paise < 0 ? '-' : ''}${Math.trunc(absolute / 100)}`
  return fraction === '' ? whole : `${whole}.${fraction}`
}

export function text(value: unknown) {
  const name = paramName(value)
  if (name !== null) {
    return bound(name)
  }
  return typeof value === 'string' || typeof value === 'number' ? String(value) : ''
}

export function rupees(value: unknown) {
  return typeof value === 'number' ? rupeesText(value) : text(value)
}

export function choice<const T extends string>(value: unknown, known: readonly T[], otherwise: T) {
  return known.find((each) => each === value) ?? otherwise
}
